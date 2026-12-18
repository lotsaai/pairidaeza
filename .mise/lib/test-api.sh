# shellcheck shell=bash

test_api_addr=127.0.0.1:17820
export PAIRIDAEZA_API_URL="http://$test_api_addr"
test_web_addr=127.0.0.1:17821
test_web_url="http://$test_web_addr"
test_model_connection=019b0a00-0000-7000-8000-000000000301

start_test_api() {
	test_api_database_url="${PAIRIDAEZA_TEST_DATABASE_URL%/*}/pairidaeza_test_$$_$RANDOM"
	DATABASE_URL=$test_api_database_url sqlx database create
	DATABASE_URL=$test_api_database_url sqlx migrate run --source crates/pairidaezad-storage/postgres/migrations
	RUST_LOG=warn PAIRIDAEZA_DATABASE_URL=$test_api_database_url PAIRIDAEZA_ADDR=$test_api_addr \
		PAIRIDAEZA_ADMIN_EMAILS=${TEST_USER_EMAIL:?} PAIRIDAEZA_COMPUTER_SETTINGS_ENABLED=true target/debug/pairidaezad &
	test_api_pid=$!
	curl --fail --silent --show-error --retry 100 --retry-delay 1 --retry-connrefused --retry-max-time 60 "$PAIRIDAEZA_API_URL/healthz"
	kill -0 "$test_api_pid"
}

export PAIRIDAEZA_TEST_CHROME
PAIRIDAEZA_TEST_CHROME=$(command -v chrome)

sign_in() {
	cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(real_provider_native_finish_and_bootstrap)'
}

test_session_sign_in() {
	sign_in && mv target/test-session/expired.json target/test-session/refreshable.json && sign_in
	PAIRIDAEZA_TEST_TOKENS=$(<target/test-session/tokens.json)
	PAIRIDAEZA_TEST_EXPIRED_TOKENS=$(<target/test-session/refreshable.json)
	export PAIRIDAEZA_TEST_TOKENS PAIRIDAEZA_TEST_EXPIRED_TOKENS
}

seed_test_api() {
	local daemon token org login
	daemon=$(mise daemons ls --json | jq --raw-output '.[] | select(.name == "postgres") | .id')
	docker exec -i "$(docker ps --quiet --filter "label=dev.mise.daemon=$daemon")" \
		psql --quiet --set ON_ERROR_STOP=1 "$test_api_database_url" <.mise/lib/seed-test-api.sql
	PAIRIDAEZA_DATABASE_URL=$test_api_database_url cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(import_test_transcripts) | test(import_test_memory)'
	docker exec -i "$(docker ps --quiet --filter "label=dev.mise.daemon=$daemon")" \
		psql --quiet --set ON_ERROR_STOP=1 "$test_api_database_url" <.mise/lib/seed-test-runs.sql
	token=$(jq --raw-output .accessToken target/test-session/tokens.json)
	org=$(curl --fail --silent --show-error --header "Authorization: Bearer $token" "$PAIRIDAEZA_API_URL/api/v1/orgs" |
		jq --exit-status --raw-output '.[] | select(.isPersonal) | .id')
	for login in '{"name":"Team glossary","origin":"https://glossary.example.com","botIds":[]}' \
		'{"name":"Status board","origin":"https://status.example.com","botIds":[]}'; do
		curl --fail --silent --show-error --output /dev/null --request POST --header "Authorization: Bearer $token" \
			--header 'Content-Type: application/json' --data "$login" "$PAIRIDAEZA_API_URL/api/v1/orgs/$org/shared-logins"
	done
	curl --fail --silent --show-error --output /dev/null --request PUT --header "Authorization: Bearer $token" \
		--header 'Content-Type: application/json' \
		--data '{"destination":{"name":"deploy-key","origin":"","auth":{"type":"command"}},"value":{"value":"seeded-value"}}' \
		"$PAIRIDAEZA_API_URL/api/v1/me/vault/items"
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
	seed_routine 127 "Morning digest" "Write a one-line good-morning greeting for the team." "0 9 * * *" false
	seed_routine 129 "Overflow digest" "Sum up the week." "0 9 * * 1" false
	local n
	for n in $(seq -w 1 50); do
		seed_routine 129 "Yearly note $n" "Write one line about the year." "0 3 1 1 *" true
	done
}

seed_routine() {
	local token
	token=$(jq --raw-output .accessToken target/test-session/tokens.json)
	jq --null-input --arg name "$2" --arg instruction "$3" --arg cron "$4" --argjson active "$5" \
		'{name: $name, instruction: $instruction, crons: [$cron], timezone: "Europe/Berlin", active: $active}' |
		curl --fail --silent --show-error --output /dev/null --request POST --header "Authorization: Bearer $token" \
			--header 'Content-Type: application/json' --data @- \
			"$PAIRIDAEZA_API_URL/api/v1/bots/019b0a00-0000-7000-8000-000000000$1/routines"
}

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

start_test_webui() {
	RUST_LOG=warn PAIRIDAEZA_DATABASE_URL=$test_api_database_url PAIRIDAEZA_WEB_DIST=target/dist/web/pairidaeza \
		PAIRIDAEZA_WEB_ADDR=$test_web_addr PAIRIDAEZA_WEB_URL=$test_web_url PAIRIDAEZA_WEB_ORIGIN=$test_web_url \
		PAIRIDAEZA_AUTH__REDIRECT_URI="$test_web_url/auth/zitadel/callback" target/debug/webui &
	test_webui_pid=$!
	curl --fail --silent --show-error --retry 100 --retry-delay 1 --retry-connrefused --retry-max-time 60 "$test_web_url/healthz"
	kill -0 "$test_webui_pid"
}

test_web_session_sign_in() {
	PAIRIDAEZA_WEB_ORIGIN=$test_web_url PAIRIDAEZA_TEST_CHROME=$(command -v chrome) \
		cargo nextest run --workspace --cargo-quiet --run-ignored ignored-only \
		-E 'test(real_provider_web_session)'
	PAIRIDAEZA_TEST_WEB_SESSION=$(<target/test-session/web-session)
	PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION=$(<target/test-session/web-session-sign-out)
	export PAIRIDAEZA_TEST_WEB_SESSION PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION
}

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
