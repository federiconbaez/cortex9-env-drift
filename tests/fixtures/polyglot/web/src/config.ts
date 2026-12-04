// process.env.DECOY_JS_COMMENT
const { STRIPE_SECRET, API_BASE_URL } = process.env;
const sentry = import.meta.env.VITE_SENTRY_DSN;
const testDb = process.env["TEST_DB_URL"] || "postgres://localhost/test";
const doc = "process.env.DECOY_JS_STRING";
const re = /"process.env.DECOY_REGEX'/;
const url = `${API_BASE_URL}/v1`;
export default { STRIPE_SECRET, sentry, testDb, doc, re, url };
