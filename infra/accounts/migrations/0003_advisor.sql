ALTER TABLE accounts ADD COLUMN advisor_enabled INTEGER NOT NULL DEFAULT 1 CHECK (advisor_enabled IN (0, 1));
