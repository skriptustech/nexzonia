-- Players sign in with Google or GitHub; the same person on both providers is two players.
CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  provider TEXT NOT NULL,
  provider_id TEXT NOT NULL,
  name TEXT NOT NULL,
  email TEXT,
  stripe_customer TEXT,
  -- The Stripe subscription status, e.g. active, past_due, canceled.
  pro_status TEXT,
  created_at INTEGER NOT NULL,
  UNIQUE (provider, provider_id)
);

-- Only a SHA-256 of each session token is stored.
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users (id),
  expires_at INTEGER NOT NULL
);

-- Stars per level, comma-separated in LEVELS order, e.g. "3,2,0".
CREATE TABLE progress (
  user_id INTEGER PRIMARY KEY REFERENCES users (id),
  stars TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
