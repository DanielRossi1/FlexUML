//! MCP prompts: ready-made workflows that guide an AI agent through the tools.
//!
//! Prompts only produce instruction text; they never read or change the
//! document. Arguments are plain strings, as the protocol requires.

use rmcp::model::{GetPromptResult, Prompt, PromptArgument, PromptMessage, Role};
use serde_json::{Map, Value};

pub const PROMPT_NAMES: &[&str] = &[
    "model_codebase_c4",
    "fix_validation_issues",
    "import_mermaid_docs",
];

/// All prompts offered by the server.
pub fn list() -> Vec<Prompt> {
    vec![
        Prompt::new(
            "model_codebase_c4",
            Some("Model a codebase or system as C4 diagrams (context, container, component)."),
            Some(vec![
                PromptArgument::new("scope")
                    .with_description("What to model: a repository, service, module or folder")
                    .with_required(true),
                PromptArgument::new("description")
                    .with_description("Optional extra context: audience, focus, known actors"),
            ]),
        )
        .with_title("Model a codebase as C4"),
        Prompt::new(
            "fix_validation_issues",
            Some("Fix the validation and layout issues of the open diagram, step by step."),
            Some(vec![PromptArgument::new("focus").with_description(
                "Optional: an issue kind, element id or area to handle first",
            )]),
        )
        .with_title("Fix validation issues"),
        Prompt::new(
            "import_mermaid_docs",
            Some("Migrate the Mermaid diagrams found in Markdown documentation to FlexUML."),
            Some(vec![
                PromptArgument::new("path")
                    .with_description("Markdown file or documentation folder to scan")
                    .with_required(true),
                PromptArgument::new("outputDir")
                    .with_description("Folder where the FlexUML files are saved (absolute path)"),
            ]),
        )
        .with_title("Import Mermaid docs"),
    ]
}

fn argument(arguments: &Map<String, Value>, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn required(arguments: &Map<String, Value>, name: &str) -> Result<String, String> {
    argument(arguments, name).ok_or_else(|| format!("missing required argument `{name}`"))
}

fn result(description: &str, text: String) -> GetPromptResult {
    GetPromptResult::new(vec![PromptMessage::new_text(Role::User, text)])
        .with_description(description)
}

/// Builds the messages of a prompt; the error is a user-facing message.
pub fn get(name: &str, arguments: &Map<String, Value>) -> Result<GetPromptResult, String> {
    match name {
        "model_codebase_c4" => {
            let scope = required(arguments, "scope")?;
            let extra = argument(arguments, "description")
                .map(|text| format!("\nExtra context from the user: {text}\n"))
                .unwrap_or_default();
            Ok(result(
                "Model a codebase as C4 diagrams",
                format!(
                    "Model `{scope}` as C4 diagrams in FlexUML.{extra}

1. Explore the code first with your own file tools: entry points, deployable units, \
datastores, external systems and the people or systems that use it. Base every element on \
something you actually found; do not invent components.
2. Call `get_catalog` and check the allowed element and relationship kinds of \
`c4-context`, `c4-container` and `c4-component`.
3. Start with the system context: `create_diagram` with kind `c4-context`, then one \
`apply_batch` with the people, the system and the external systems and their \
`c4_uses` relationships (label each with what it is used for). Describe semantics only: \
omit x, y, width, height and waypoints.
4. Add a `c4-container` diagram for the containers (applications, services, databases) and \
a `c4-component` diagram only for the one or two containers that matter most. Use `props` \
such as `technology` where the catalog supports it.
5. Before committing a large batch, call `preview_batch` to see the change summary and \
layout report. After each batch, check `validation` in the result and call `layout_diagram` \
if the diagram has grown.
6. Call `render_diagram` and look at the picture: fix overlapping or unreadable labels \
(shorten names, reduce elements per diagram), and use `undo` if a change made it worse.
7. Save each diagram with `save_document` to a path the user approves, and summarize which \
parts of the code each diagram covers and what you left out."
                ),
            ))
        }
        "fix_validation_issues" => {
            let focus = argument(arguments, "focus")
                .map(|text| format!("\nStart with: {text}\n"))
                .unwrap_or_default();
            Ok(result(
                "Fix validation and layout issues",
                format!(
                    "Fix the validation and layout issues of the diagram that is open in \
FlexUML.{focus}

1. Call `validate_diagram` and read every error and warning: semantic errors first, then \
blocking layout issues, then warnings. Isolated elements are informational.
2. Fix semantic errors with `update_element`, `update_relationship`, `remove_element` or \
`remove_relationship`, or with one `apply_batch`. Never use `override: true` just to make a \
check pass.
3. For layout issues, prefer letting FlexUML decide: remove explicit coordinates and \
waypoints you added, then call `layout_diagram` (locked elements and locked routes are respected, unlock a route with `update_relationship` `locked: false` if it is the problem).
4. When several changes are needed, call `preview_batch` with the same operations first \
and read the change summary and the resulting validation; apply with `apply_batch` only if \
the result is better.
5. Call `validate_diagram` again. Repeat until there are no errors; explain any warning you \
leave on purpose. If an edit made things worse, call `undo`.
6. Finish with `render_diagram` to check the result visually and report what you changed."
                ),
            ))
        }
        "import_mermaid_docs" => {
            let path = required(arguments, "path")?;
            let output = argument(arguments, "outputDir")
                .map(|dir| format!("save the files in `{dir}`"))
                .unwrap_or_else(|| {
                    "save the files next to the source document, in a `diagrams` folder, after \
asking the user to confirm the location"
                        .to_owned()
                });
            Ok(result(
                "Import Mermaid diagrams from documentation",
                format!(
                    "Migrate the Mermaid diagrams in `{path}` to FlexUML.

1. Find the Markdown files under `{path}` that contain ```mermaid blocks, using your own \
file tools. List them with the number of blocks.
2. For each file, call `import_mermaid` with the file content as `source` (without `open`). \
Supported: flowchart, sequence, class, state and C4. Read the returned `issues`: blocks \
marked `[not imported]` use unsupported syntax; report them instead of rewriting them \
silently.
3. Load each imported diagram into the editor: `import_mermaid` with `open: true` for a \
single-diagram source, or `apply_markdown` with the returned Markdown. Then call \
`validate_diagram`, and `layout_diagram` if there are issues.
4. Check the result with `render_diagram` and compare it with the original block.
5. Then {output}, using `save_document` with a descriptive file name per diagram.
6. Report a table: source file, block, imported or not, output file, remaining issues. Do \
not edit or delete the original documents unless the user asks."
                ),
            ))
        }
        other => Err(format!("unknown prompt `{other}`")),
    }
}
