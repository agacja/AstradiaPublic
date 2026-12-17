-- Existing platform schema, extracted unchanged from the retired Node bootstrap.
-- For provisioning empty databases and local tests only; production startup does not run this.
-- Apply the Go social SQL migrations separately when provisioning a complete new database.

CREATE TABLE IF NOT EXISTS users (
  id VARCHAR(64) PRIMARY KEY,
  email VARCHAR(255) UNIQUE NOT NULL,
  password_hash VARCHAR(255) NOT NULL,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  subscription_status VARCHAR(20) DEFAULT 'none',
  subscription_provider VARCHAR(20),
  subscription_expires_at TIMESTAMP,
  stripe_customer_id VARCHAR(255),
  stripe_subscription_id VARCHAR(255),
  nowpayments_order_id VARCHAR(255)
);

CREATE TABLE IF NOT EXISTS payments (
  id VARCHAR(64) PRIMARY KEY,
  user_id VARCHAR(64) REFERENCES users(id),
  provider VARCHAR(20) NOT NULL,
  amount DECIMAL(10, 2) NOT NULL,
  currency VARCHAR(10) NOT NULL,
  status VARCHAR(20) NOT NULL,
  external_id VARCHAR(255),
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  completed_at TIMESTAMP
);

ALTER TABLE users ADD COLUMN IF NOT EXISTS password_hash_bytes BYTEA;

-- How long a membership is a Markets one (no date: for as long as it lasts),
-- and what a payment is for (none: Markets, the only plan there was).
ALTER TABLE users ADD COLUMN IF NOT EXISTS markets_until TIMESTAMP;
ALTER TABLE payments ADD COLUMN IF NOT EXISTS plan VARCHAR(16);
ALTER TABLE payments ADD COLUMN IF NOT EXISTS list_price_cents INTEGER;

CREATE INDEX IF NOT EXISTS idx_users_email ON users(email);
CREATE INDEX IF NOT EXISTS idx_users_stripe_customer ON users(stripe_customer_id);
CREATE INDEX IF NOT EXISTS idx_payments_user ON payments(user_id);
CREATE INDEX IF NOT EXISTS idx_payments_external ON payments(external_id);
CREATE INDEX IF NOT EXISTS idx_payments_status ON payments(status);
CREATE INDEX IF NOT EXISTS idx_payments_created ON payments(created_at);

CREATE TABLE IF NOT EXISTS bot_trades (
  id SERIAL PRIMARY KEY,
  user_id VARCHAR(64) NOT NULL,
  coin VARCHAR(20) NOT NULL,
  action VARCHAR(20) NOT NULL,
  side VARCHAR(10) NOT NULL,
  size DECIMAL(20, 10),
  price DECIMAL(20, 2),
  leverage INTEGER DEFAULT 1,
  status VARCHAR(20) NOT NULL,
  error TEXT,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_bot_trades_user ON bot_trades(user_id);
CREATE INDEX IF NOT EXISTS idx_bot_trades_created ON bot_trades(created_at);
CREATE INDEX IF NOT EXISTS idx_bot_trades_user_created ON bot_trades(user_id, created_at DESC);

ALTER TABLE users ADD COLUMN IF NOT EXISTS nowpayments_order_id VARCHAR(255);

ALTER TABLE users ADD COLUMN IF NOT EXISTS alchemy_id VARCHAR(255);
ALTER TABLE users ADD COLUMN IF NOT EXISTS wallet_address VARCHAR(255);

CREATE INDEX IF NOT EXISTS idx_users_alchemy_id ON users(alchemy_id);

ALTER TABLE users ADD COLUMN IF NOT EXISTS hyperliquid_api_key_encrypted TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS hl_key_cipher BYTEA;
ALTER TABLE users ADD COLUMN IF NOT EXISTS trading_bot_enabled BOOLEAN DEFAULT false;
CREATE INDEX IF NOT EXISTS idx_users_bot_enabled ON users(trading_bot_enabled) WHERE trading_bot_enabled = true;
ALTER TABLE users ADD COLUMN IF NOT EXISTS bot_enabled_coins TEXT[] DEFAULT ARRAY['BTC'];

ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_date VARCHAR(10);
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_time VARCHAR(5);
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_location TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_latitude DECIMAL(10, 7);
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_longitude DECIMAL(10, 7);
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_timezone_offset INTEGER;
ALTER TABLE users ADD COLUMN IF NOT EXISTS current_location TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS current_latitude DECIMAL(10, 7);
ALTER TABLE users ADD COLUMN IF NOT EXISTS current_longitude DECIMAL(10, 7);

CREATE TABLE IF NOT EXISTS affiliates (
  id VARCHAR(64) PRIMARY KEY,
  code VARCHAR(50) UNIQUE NOT NULL,
  wallet_address VARCHAR(255),
  email VARCHAR(255),
  commission_percent INTEGER NOT NULL DEFAULT 40,
  discount_percent INTEGER NOT NULL DEFAULT 10,
  active BOOLEAN DEFAULT true,
  total_earnings DECIMAL(12, 2) DEFAULT 0,
  total_referrals INTEGER DEFAULT 0,
  pending_payout DECIMAL(12, 2) DEFAULT 0,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_affiliates_code ON affiliates(code);
CREATE INDEX IF NOT EXISTS idx_affiliates_active ON affiliates(active);

CREATE TABLE IF NOT EXISTS referrals (
  id VARCHAR(64) PRIMARY KEY,
  affiliate_id VARCHAR(64) REFERENCES affiliates(id),
  user_id VARCHAR(64) REFERENCES users(id),
  payment_id VARCHAR(64),
  original_amount DECIMAL(10, 2) NOT NULL,
  paid_amount DECIMAL(10, 2) NOT NULL,
  commission_amount DECIMAL(10, 2) NOT NULL,
  status VARCHAR(20) DEFAULT 'pending',
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_referrals_affiliate ON referrals(affiliate_id);
CREATE INDEX IF NOT EXISTS idx_referrals_user ON referrals(user_id);
CREATE INDEX IF NOT EXISTS idx_referrals_status ON referrals(status);

ALTER TABLE users ADD COLUMN IF NOT EXISTS referred_by_code VARCHAR(50);

ALTER TABLE users ADD COLUMN IF NOT EXISTS solana_private_key_encrypted TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS solana_key_cipher BYTEA;
ALTER TABLE users ADD COLUMN IF NOT EXISTS pump_bot_enabled BOOLEAN DEFAULT false;
ALTER TABLE users ADD COLUMN IF NOT EXISTS pump_enabled_tokens TEXT[] DEFAULT '{}';

ALTER TABLE users ADD COLUMN IF NOT EXISTS ignore_personal_luck BOOLEAN DEFAULT false;

ALTER TABLE users ADD COLUMN IF NOT EXISTS privy_agent_wallet_id VARCHAR(255);
ALTER TABLE users ADD COLUMN IF NOT EXISTS privy_agent_address VARCHAR(255);
ALTER TABLE users ADD COLUMN IF NOT EXISTS privy_agent_registered BOOLEAN DEFAULT false;
