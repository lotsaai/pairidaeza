# shellcheck shell=bash
# Sourced by the UI test tasks. The app under test talks to a real pairidaezad: each test run gets one server on its own
# PostgreSQL database (start_test_api, removed by stop_test_api), and no other server is started or used. The run's sign-in
# (test_session_sign_in) loads the workspace against that server, which records the test user; seed_test_api then adds the bots
# the tests start from. Test files read the tokens from PAIRIDAEZA_TEST_TOKENS and PAIRIDAEZA_TEST_EXPIRED_TOKENS.

test_api_addr=127.0.0.1:17820
export PAIRIDAEZA_API_URL="http://$test_api_addr"

# Starts one fresh API and database for the whole test run. A task traps EXIT with stop_test_api first.
start_test_api() {
	test_api_database_url="${PAIRIDAEZA_DATABASE_URL%/*}/pairidaeza_test_$$_$RANDOM"
	DATABASE_URL=$test_api_database_url sqlx database create
	DATABASE_URL=$test_api_database_url sqlx migrate run --source crates/pairidaezad-storage/postgres/migrations
	RUST_LOG=warn PAIRIDAEZA_DATABASE_URL=$test_api_database_url PAIRIDAEZA_ADDR=$test_api_addr target/debug/pairidaezad &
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

# Adds the bots the tests start from, in the test user's default space: after test_session_sign_in, which records the user.
seed_test_api() {
	docker compose exec -T postgres psql --quiet --set ON_ERROR_STOP=1 "$test_api_database_url" <.mise/lib/seed-test-api.sql
}

# Stops the API the run started and drops its database.
stop_test_api() {
	if [[ -n "${test_api_pid:-}" ]]; then
		kill "$test_api_pid"
		wait "$test_api_pid" || true
	fi
	if [[ -n "${test_api_database_url:-}" ]]; then
		DATABASE_URL=$test_api_database_url sqlx database drop -y
	fi
}
