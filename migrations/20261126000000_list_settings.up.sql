-- Key/value settings that list administrators can change at runtime (e.g. the main/extended list brackets).
CREATE TABLE list_settings (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
