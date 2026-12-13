# shellcheck shell=bash
# Sourced by the UI test tasks. The app under test talks to a real pairidaezad: each test run gets one server on its own
# PostgreSQL database (start_test_api, removed by stop_test_api). The browser UI task also starts the run's own webui in front of
# it (start_test_webui). The run's sign-in (test_session_sign_in) loads the workspace against the API, which records the test user;
# seed_test_api then adds the bots the tests start from. Test files read the tokens from PAIRIDAEZA_TEST_TOKENS and
# PAIRIDAEZA_TEST_EXPIRED_TOKENS, and the browser sessions from PAIRIDAEZA_TEST_WEB_SESSION (shared) and
# PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION (the one test that logs out: logout destroys its session).

test_api_addr=127.0.0.1:17820
export PAIRIDAEZA_API_URL="http://$test_api_addr"
# The run's browser server: its own origin and registered callback, apart from the development one.
test_web_addr=127.0.0.1:17821
test_web_url="http://$test_web_addr"
# The id of the test user's model connection (seed_test_api), fixed so the run's data is known in advance.
test_model_connection=019b0a00-0000-7000-8000-000000000301

# Starts one fresh API and database for the whole test run. A task traps EXIT with stop_test_api first.
start_test_api() {
	test_api_database_url="${PAIRIDAEZA_TEST_DATABASE_URL%/*}/pairidaeza_test_$$_$RANDOM"
	DATABASE_URL=$test_api_database_url sqlx database create
	DATABASE_URL=$test_api_database_url sqlx migrate run --source crates/pairidaezad-storage/postgres/migrations
	RUST_LOG=warn PAIRIDAEZA_DATABASE_URL=$test_api_database_url PAIRIDAEZA_ADDR=$test_api_addr \
		PAIRIDAEZA_ADMIN_EMAILS=${TEST_USER_EMAIL:?} PAIRIDAEZA_COMPUTER_SETTINGS_ENABLED=true target/debug/pairidaezad &
	test_api_pid=$!
	curl --fail --silent --show-error --retry 100 --retry-delay 1 --retry-connrefused --retry-max-time 60 "$PAIRIDAEZA_API_URL/healthz"
	# Another server on the port answers the health check too: the run's own API must still be running.
	kill -0 "$test_api_pid"
}

sign_in() {
	PAIRIDAEZA_TEST_CHROME=$(command -v chrome) cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(real_provider_native_finish_and_bootstrap)'
}

# Signs TEST_USER in twice per run through the native flow, against the run's API. A refresh replaces the access token, so the
# test that refreshes gets a sign-in of its own (its expired copy, refreshable.json) and every other file shares the other
# (tokens.json).
test_session_sign_in() {
	sign_in && mv target/test-session/expired.json target/test-session/refreshable.json && sign_in
	PAIRIDAEZA_TEST_TOKENS=$(<target/test-session/tokens.json)
	PAIRIDAEZA_TEST_EXPIRED_TOKENS=$(<target/test-session/refreshable.json)
	export PAIRIDAEZA_TEST_TOKENS PAIRIDAEZA_TEST_EXPIRED_TOKENS
}

# Adds the bots the tests start from, in the test user's default space, then their transcripts: after test_session_sign_in, which
# records the user. psql runs in the postgres daemon's container, which mise labels with the daemon's id. The transcripts and the
# space's shared memory are sealed like sent messages and a bot's memory tool's writes, so the API's own code stores them
# (crates/pairidaezad/tests/test_transcripts.rs and test_memory.rs), then the runs Activity lists,
# some of which answer those messages (seed-test-runs.sql). Then gives the test user the
# main model their messages run on: the test model mise.toml names (PAIRIDAEZA_TEST_MODEL_*), saved through the API as the Models
# page saves a connection. Then the routines the routine tests start from, created through the API as the routine editor creates
# them (their instructions are sealed, so SQL cannot write them), in the zone the routine tests give the app (Europe/Berlin).
seed_test_api() {
	local daemon token
	daemon=$(mise daemons ls --json | jq --raw-output '.[] | select(.name == "postgres") | .id')
	docker exec -i "$(docker ps --quiet --filter "label=dev.mise.daemon=$daemon")" \
		psql --quiet --set ON_ERROR_STOP=1 "$test_api_database_url" <.mise/lib/seed-test-api.sql
	PAIRIDAEZA_DATABASE_URL=$test_api_database_url cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(import_test_transcripts) | test(import_test_memory)'
	docker exec -i "$(docker ps --quiet --filter "label=dev.mise.daemon=$daemon")" \
		psql --quiet --set ON_ERROR_STOP=1 "$test_api_database_url" <.mise/lib/seed-test-runs.sql
	token=$(jq --raw-output .accessToken target/test-session/tokens.json)
	# The key goes on stdin, not the command line, so no process listing shows it.
	jq --null-input --arg provider "$PAIRIDAEZA_TEST_MODEL_PROVIDER" --arg base_url "$PAIRIDAEZA_TEST_MODEL_BASE_URL" \
		--arg key "${!PAIRIDAEZA_TEST_MODEL_KEY_VAR:?$PAIRIDAEZA_TEST_MODEL_KEY_VAR is required}" \
		'{provider: $provider, label: "Test model", baseUrl: $base_url, apiKey: $key}' |
		curl --fail --silent --show-error --request PUT --header "Authorization: Bearer $token" \
			--header 'Content-Type: application/json' --data @- "$PAIRIDAEZA_API_URL/api/v1/me/credentials/$test_model_connection"
	jq --null-input --arg provider "$PAIRIDAEZA_TEST_MODEL_PROVIDER" --arg model "$PAIRIDAEZA_TEST_MODEL" \
		--arg connection "$test_model_connection" \
		'{primary: {provider: $provider, modelId: $model, credentialId: $connection}, backups: []}' |
		curl --fail --silent --show-error --request PUT --header "Authorization: Bearer $token" \
			--header 'Content-Type: application/json' --data @- "$PAIRIDAEZA_API_URL/api/v1/me/models/main"
	# A run's instruction needs nothing from the chat (which is empty), so the model answers rather than asking what to sum up.
	seed_routine 127 "Morning digest" "Write a one-line good-morning greeting for the team." "0 9 * * *" false
	# Pocket crowd holds a paused routine, listed first, and as many active routines as a bot may (50), yearly so none fires during a
	# run.
	seed_routine 129 "Overflow digest" "Sum up the week." "0 9 * * 1" false
	local n
	for n in $(seq -w 1 50); do
		seed_routine 129 "Yearly note $n" "Write one line about the year." "0 3 1 1 *" true
	done
}

# Creates a routine of the seeded bot whose id ends in <bot> (the first argument) through the API, as the test user: then its name,
# instruction, cron and whether it is active.
seed_routine() {
	local token
	token=$(jq --raw-output .accessToken target/test-session/tokens.json)
	jq --null-input --arg name "$2" --arg instruction "$3" --arg cron "$4" --argjson active "$5" \
		'{name: $name, instruction: $instruction, crons: [$cron], timezone: "Europe/Berlin", active: $active}' |
		curl --fail --silent --show-error --output /dev/null --request POST --header "Authorization: Bearer $token" \
			--header 'Content-Type: application/json' --data @- \
			"$PAIRIDAEZA_API_URL/api/v1/bots/019b0a00-0000-7000-8000-000000000$1/routines"
}

# Runs every acceptance scenario against the run's API, seeded ones included, and records their exchanges for the browser UI tests to
# replay. They are written apart and replace app/testing/recordings only once every scenario passed, with the hash of what they were
# recorded from (`mise run recordings:stamp`), so the recordings are always one whole run. What the web app sends the browser server
# (sign-out) goes to the run's own, on the second browser session: signing out destroys it. After seed_test_api and
# test_web_session_sign_in.
record_api() {
	local recorded=target/recordings
	rm -rf "$recorded"
	PAIRIDAEZA_ACCEPTANCE_TOKEN=$(jq --raw-output .accessToken target/test-session/tokens.json) \
		PAIRIDAEZA_ACCEPTANCE_WEB_URL=$test_web_url PAIRIDAEZA_ACCEPTANCE_WEB_SESSION=$PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION \
		target/debug/api-acceptance --seeded --record "$recorded"
	rm -rf app/testing/recordings
	mkdir -p app/testing/recordings
	mv "$recorded"/*.recording.json app/testing/recordings/
	mise run recordings:stamp
}

# Starts the run's browser server in front of the run's API, with its sessions in the run's database. After start_test_api.
start_test_webui() {
	RUST_LOG=warn PAIRIDAEZA_DATABASE_URL=$test_api_database_url PAIRIDAEZA_WEB_DIST=target/dist/web/pairidaeza \
		PAIRIDAEZA_WEB_ADDR=$test_web_addr PAIRIDAEZA_WEB_URL=$test_web_url PAIRIDAEZA_WEB_ORIGIN=$test_web_url \
		PAIRIDAEZA_AUTH__REDIRECT_URI="$test_web_url/auth/zitadel/callback" target/debug/webui &
	test_webui_pid=$!
	curl --fail --silent --show-error --retry 100 --retry-delay 1 --retry-connrefused --retry-max-time 60 "$test_web_url/healthz"
	# Another server on the port answers the health check too: the run's own browser server must still be running.
	kill -0 "$test_webui_pid"
}

# Signs TEST_USER in twice through the run's browser server. Logging out destroys the session it is sent on, so the acceptance run's
# sign-out gets the second sign-in and the browser server's own tests share the first.
test_web_session_sign_in() {
	PAIRIDAEZA_WEB_ORIGIN=$test_web_url PAIRIDAEZA_TEST_CHROME=$(command -v chrome) \
		cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(real_provider_web_session)'
	PAIRIDAEZA_TEST_WEB_SESSION=$(<target/test-session/web-session)
	PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION=$(<target/test-session/web-session-sign-out)
	export PAIRIDAEZA_TEST_WEB_SESSION PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION
}

# Stops the servers the run started and drops its database.
stop_test_api() {
	if [[ -n "${test_webui_pid:-}" ]]; then
		kill "$test_webui_pid"
		wait "$test_webui_pid" || true
	fi
	if [[ -n "${test_api_pid:-}" ]]; then
		kill "$test_api_pid"
		wait "$test_api_pid" || true
	fi
	if [[ -n "${test_api_database_url:-}" ]]; then
		DATABASE_URL=$test_api_database_url sqlx database drop -y
	fi
}
