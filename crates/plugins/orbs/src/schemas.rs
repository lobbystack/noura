//! The object types the Orbs plugin registers: Orbs and their run records.
//! The shared fixtures under `docs/workspace-format/fixtures` hold the same
//! schemas.

/// An Orb's own file.
pub(crate) const ORB: &str = "orb";

/// The record of one run of an Orb.
pub(crate) const ORB_RUN: &str = "orb-run";

pub(crate) const ORB_SCHEMA: &str = r#"{"properties":[
  {"name":"avatar","kind":"string","nullable":true},
  {"name":"color","kind":{"enum":["red","orange","yellow","green","blue","purple","brown","gray"]},"nullable":true},
  {"name":"provider","kind":"string","nullable":true},
  {"name":"model","kind":"string","nullable":true},
  {"name":"effort","kind":{"enum":["off","low","medium","high","xhigh","max"]},"nullable":true},
  {"name":"tools","kind":{"list":"string"},"default":[]},
  {"name":"reads","kind":{"list":{"reference":"*"}},"default":[]},
  {"name":"writes","kind":{"list":"string"},"default":[]},
  {"name":"memory","kind":{"reference":"*"},"nullable":true},
  {"name":"triggers","kind":{"list":"string"},"default":[]},
  {"name":"routines","kind":{"list":{"object":[
    {"name":"id","kind":"string"},
    {"name":"title","kind":"string"},
    {"name":"trigger","kind":"string"},
    {"name":"task","kind":"string","nullable":true},
    {"name":"enabled","kind":"boolean"}
  ]}},"default":[]},
  {"name":"network","kind":{"list":"string"},"default":[]},
  {"name":"connectors","kind":{"list":"string"},"default":[]},
  {"name":"env","kind":{"list":"string"},"default":[]},
  {"name":"code","kind":"boolean","default":false},
  {"name":"browser","kind":"boolean","default":false},
  {"name":"full_access","kind":"boolean","default":false},
  {"name":"approval","kind":{"enum":["auto","ask"]},"default":"auto"},
  {"name":"paused","kind":"boolean","default":false}
]}"#;

pub(crate) const ORB_RUN_SCHEMA: &str = r#"{"properties":[
  {"name":"orb_id","kind":{"id":"orb"}},
  {"name":"chat_id","kind":{"id":"chat"}},
  {"name":"title","kind":"string","nullable":true},
  {"name":"started_by","kind":{"enum":["you","schedule","event"]}},
  {"name":"trigger","kind":"string","nullable":true},
  {"name":"trigger_key","kind":"string","nullable":true},
  {"name":"object_id","kind":"string","nullable":true},
  {"name":"slot","kind":"date","nullable":true},
  {"name":"status","kind":{"enum":["queued","running","waiting","succeeded","failed","interrupted","cancelled"]}},
  {"name":"error_code","kind":"string","nullable":true},
  {"name":"tool_calls","kind":"number","default":0},
  {"name":"quiet","kind":"boolean","default":false},
  {"name":"resumed","kind":"number","default":0},
  {"name":"step","kind":"number","default":0},
  {"name":"executor","kind":"string","nullable":true},
  {"name":"epoch","kind":"number","default":0},
  {"name":"step_epochs","kind":{"list":"number"},"default":[]},
  {"name":"turn","kind":"number","nullable":true},
  {"name":"manifest_version","kind":"number","nullable":true},
  {"name":"toolchains","kind":{"list":"string"},"default":[]},
  {"name":"programs","kind":{"list":"string"},"default":[]},
  {"name":"rebuildable","kind":{"list":{"object":[
    {"name":"path","kind":"string"},
    {"name":"lockfile","kind":"string"},
    {"name":"command","kind":"string"}
  ]}},"default":[]},
  {"name":"base_archive","kind":"string","nullable":true},
  {"name":"delta_archive","kind":"string","nullable":true},
  {"name":"browser_state","kind":"string","nullable":true},
  {"name":"budgets","kind":"number","default":1},
  {"name":"limit","kind":{"enum":["rounds","time","tokens","money","denials","question"]},"nullable":true},
  {"name":"input_tokens","kind":"number","default":0},
  {"name":"output_tokens","kind":"number","default":0},
  {"name":"seconds","kind":"number","default":0},
  {"name":"denials","kind":"number","default":0},
  {"name":"finished","kind":"date","nullable":true},
  {"name":"undo","kind":{"enum":["undoing","undone","expired"]},"nullable":true},
  {"name":"services","kind":{"list":"string"},"default":[]},
  {"name":"place","kind":"string","nullable":true},
  {"name":"moved_line","kind":"string","nullable":true},
  {"name":"continued_line","kind":"string","nullable":true},
  {"name":"untrusted","kind":{"list":{"object":[
    {"name":"step","kind":"number"},
    {"name":"label","kind":{"enum":["web","member","plugin","mcp","command","download","browser"]}},
    {"name":"source","kind":"string"}
  ]}},"default":[]},
  {"name":"stop_requested","kind":"boolean","default":false}
]}"#;
