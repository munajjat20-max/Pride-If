/// GBNF grammars staged for `--features local-llm` (`llama-cpp-2` grammar-constrained sampler).
pub const DM_REPLY_GBNF: &str = r#"
root   ::= "{" ws "\"reply\":" ws string "," ws "\"affinity_delta\":" ws int "," ws "\"trust_delta\":" ws int "," ws "\"tension_delta\":" ws int "," ws "\"aura_delta\":" ws num "," ws "\"humor_delta\":" ws num "," ws "\"mood\":" ws mood "," ws "\"importance\":" ws imp "," ws "\"new_memory\":" ws string "}" ws
mood   ::= "\"neutral\"" | "\"happy\"" | "\"flirty\"" | "\"annoyed\"" | "\"angry\"" | "\"nervous\"" | "\"sad\"" | "\"smug\"" | "\"sleepy\""
imp    ::= [1-9] | "10"
int    ::= "-"? [0-9] [0-9]?
num    ::= "-"? [0-9] ("." [0-9])?
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;

pub const SOCIAL_POST_GBNF: &str = r#"
root   ::= "{" ws "\"content\":" ws string "," ws "\"mood\":" ws string "," ws "\"topic_tag\":" ws string "," ws "\"importance\":" ws imp "," ws "\"memory_note\":" ws string "}" ws
imp    ::= [1-9] | "10"
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;

pub const POST_REPLY_GBNF: &str = r#"
root   ::= "{" ws "\"reply\":" ws string "," ws "\"affinity_delta\":" ws int "," ws "\"aura_delta\":" ws num "," ws "\"humor_delta\":" ws num "," ws "\"importance\":" ws imp "," ws "\"memory_note\":" ws string "}" ws
imp    ::= [1-9] | "10"
int    ::= "-"? [0-9] [0-9]?
num    ::= "-"? [0-9] ("." [0-9])?
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;

pub const ARC_EVAL_GBNF: &str = r#"
root   ::= "{" ws "\"delta_progress\":" ws int "," ws "\"recap_bullet\":" ws string "," ws "\"trigger_alt_path\":" ws bool "}" ws
bool   ::= "true" | "false"
int    ::= "-"? [0-9] [0-9]?
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;

pub const REFLECTION_GBNF: &str = r#"
root   ::= "{" ws "\"summary\":" ws string "," ws "\"importance\":" ws imp "}" ws
imp    ::= [1-9] | "10"
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;

pub const BLANK_SLATE_GBNF: &str = r#"
root   ::= "{" ws "\"inferred_profile\":" ws string "}" ws
string ::= "\"" ( [^"\\\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws     ::= [ \t\n]*
"#;
