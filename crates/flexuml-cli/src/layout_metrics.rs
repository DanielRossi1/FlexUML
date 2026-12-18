//! Output of `flexuml check <file> --metrics`: layout quality numbers as a
//! text table or, with `--json`, as a JSON document.

use flexuml_domain::layout::metrics::{layout_metrics, LayoutMetrics};
use flexuml_domain::{auto_layout, Diagram, LayoutDirection, LayoutOptions};

/// Measures `diagram`; with `auto_layout_first` the diagram is laid out in
/// memory first (the file itself is never changed).
pub fn print_metrics(
    file: &str,
    diagram: &Diagram,
    options: &LayoutOptions,
    json: bool,
    auto_layout_first: bool,
) -> Result<(), String> {
    let laid_out;
    let measured = if auto_layout_first {
        laid_out = auto_layout(diagram, options, LayoutDirection::LeftToRight);
        &laid_out
    } else {
        diagram
    };
    let metrics = layout_metrics(measured, options);
    if json {
        let report = serde_json::json!({
            "file": file,
            "metrics": metrics_json(&metrics),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
        );
    } else {
        print_text(file, &metrics);
    }
    Ok(())
}

fn metrics_json(m: &LayoutMetrics) -> serde_json::Value {
    serde_json::json!({
        "elements": m.elements,
        "relationships": m.relationships,
        "routedRelationships": m.routed_relationships,
        "crossings": m.crossings,
        "totalEdgeLength": m.total_edge_length,
        "maxEdgeLength": m.max_edge_length,
        "diagonal": m.diagonal,
        "maxEdgeLengthOverDiagonal": m.max_edge_length_over_diagonal,
        "meanBends": m.mean_bends,
        "maxBends": m.max_bends,
        "edgesOver4Bends": m.edges_over_4_bends,
        "density": m.density,
        "containers": m.containers,
        "containerSlackSum": m.container_slack_sum,
        "containerSlackMax": m.container_slack_max,
        "containerInnerDensityMean": m.container_inner_density_mean,
        "containerInnerDensityMax": m.container_inner_density_max,
        "connectedContainerDistance": m.connected_container_distance,
        "allContainerDistance": m.all_container_distance,
        "proximityRatio": m.proximity_ratio,
        "labelRouteDistanceMax": m.label_route_distance_max,
        "labelRouteDistanceMean": m.label_route_distance_mean,
        "blockingByKind": m.blocking_by_kind,
        "warningsByKind": m.warnings_by_kind,
    })
}

fn print_text(file: &str, m: &LayoutMetrics) {
    println!("Layout metrics for {file}:");
    println!(
        "  elements {}  relationships {}  routed {}",
        m.elements, m.relationships, m.routed_relationships
    );
    println!(
        "  crossings {}  total length {:.0}  max length / diagonal {:.2}",
        m.crossings, m.total_edge_length, m.max_edge_length_over_diagonal
    );
    println!(
        "  bends mean {:.2} max {}  routes over 4 bends {}",
        m.mean_bends, m.max_bends, m.edges_over_4_bends
    );
    println!("  density {:.2}", m.density);
    println!(
        "  containers {}  slack sum {:.2} max {:.2}",
        m.containers, m.container_slack_sum, m.container_slack_max
    );
    println!(
        "  proximity ratio {:.2} (connected {:.3} / all {:.3} of diagonal)",
        m.proximity_ratio, m.connected_container_distance, m.all_container_distance
    );
    println!(
        "  label-to-route distance max {:.1} mean {:.1}",
        m.label_route_distance_max, m.label_route_distance_mean
    );
    print_counts("blocking", &m.blocking_by_kind);
    print_counts("warnings", &m.warnings_by_kind);
}

fn print_counts(title: &str, counts: &std::collections::BTreeMap<String, usize>) {
    if counts.is_empty() {
        println!("  {title}: none");
        return;
    }
    let items: Vec<String> = counts.iter().map(|(k, v)| format!("{k} x{v}")).collect();
    println!("  {title}: {}", items.join(", "));
}
