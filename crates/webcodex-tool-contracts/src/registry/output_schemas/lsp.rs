use serde_json::{Map, Value};
use webcodex_core::lsp_bridge::{
    CallHierarchyResult, DocumentDiagnosticsResult, DocumentSymbolsResult, HoverResult,
    LocationsResult, LspStatusResult, WorkspaceSymbolsResult,
};

use super::common::{
    array_schema, open_object_schema, typed_output_properties,
    wrapped_output_schema_from_properties, wrapped_typed_output_schema,
};

fn unified_query_lsp_output_schema() -> Value {
    let mut properties = Map::new();
    properties.extend(typed_output_properties::<LspStatusResult>(vec![(
        "servers",
        array_schema(
            open_object_schema("Language server status entry without absolute executable paths."),
            "Per-language server availability and running state.",
        ),
    )]));
    properties.extend(typed_output_properties::<DocumentDiagnosticsResult>(
        Vec::new(),
    ));
    properties.extend(typed_output_properties::<HoverResult>(Vec::new()));
    properties.extend(typed_output_properties::<WorkspaceSymbolsResult>(Vec::new()));
    properties.extend(typed_output_properties::<DocumentSymbolsResult>(vec![(
        "symbols",
        array_schema(
            open_object_schema("Document symbol node or workspace symbol entry."),
            "Bounded document symbol tree or workspace symbol results.",
        ),
    )]));
    properties.extend(typed_output_properties::<LocationsResult>(vec![(
        "locations",
        array_schema(
            open_object_schema("Project-relative location with range."),
            "Bounded project-relative locations.",
        ),
    )]));
    properties.extend(typed_output_properties::<CallHierarchyResult>(vec![
        (
            "roots",
            array_schema(
                open_object_schema("Normalized project-local call-hierarchy root symbol."),
                "Bounded normalized prepareCallHierarchy roots.",
            ),
        ),
        (
            "edges",
            array_schema(
                open_object_schema("Normalized project-local call edge."),
                "Breadth-first flattened call edges.",
            ),
        ),
    ]));
    wrapped_output_schema_from_properties(properties)
}

pub(super) fn output_schema_for_tool(name: &str) -> Option<Value> {
    match name {
        "query_lsp" => Some(unified_query_lsp_output_schema()),
        "get_lsp_status" => Some(wrapped_typed_output_schema::<LspStatusResult>(vec![(
            "servers",
            array_schema(
                open_object_schema(
                    "Language server status entry without absolute executable paths.",
                ),
                "Per-language server availability and running state.",
            ),
        )])),
        "list_document_symbols" => {
            Some(wrapped_typed_output_schema::<DocumentSymbolsResult>(vec![
                (
                    "symbols",
                    array_schema(
                        open_object_schema("Document symbol node with name/kind/range/children."),
                        "Bounded hierarchical symbol tree.",
                    ),
                ),
            ]))
        }
        "read_document_diagnostics" => Some(
            wrapped_typed_output_schema::<DocumentDiagnosticsResult>(Vec::new()),
        ),
        "read_symbol_hover" => Some(wrapped_typed_output_schema::<HoverResult>(Vec::new())),
        "list_workspace_symbols" => Some(wrapped_typed_output_schema::<WorkspaceSymbolsResult>(
            Vec::new(),
        )),
        "find_definition" | "find_references" => {
            Some(wrapped_typed_output_schema::<LocationsResult>(vec![(
                "locations",
                array_schema(
                    open_object_schema("Project-relative location with range."),
                    "Bounded project-relative locations.",
                ),
            )]))
        }
        "read_call_hierarchy" => Some(wrapped_typed_output_schema::<CallHierarchyResult>(vec![
            (
                "roots",
                array_schema(
                    open_object_schema("Normalized project-local call-hierarchy root symbol."),
                    "Bounded normalized prepareCallHierarchy roots.",
                ),
            ),
            (
                "edges",
                array_schema(
                    open_object_schema("Normalized project-local call edge."),
                    "Breadth-first flattened call edges.",
                ),
            ),
        ])),
        _ => None,
    }
}
