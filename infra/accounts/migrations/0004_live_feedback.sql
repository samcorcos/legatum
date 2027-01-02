ALTER TABLE accounts ADD COLUMN live_feedback_allowed INTEGER NOT NULL DEFAULT 0 CHECK (live_feedback_allowed IN (0, 1));
