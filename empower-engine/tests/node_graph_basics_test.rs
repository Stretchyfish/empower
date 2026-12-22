use empower_engine::{
    self,
    assets::AssetKind,
    node_graph::node::node_kind::{
        BranchNode, ImageNode, ListNode, LoopNode, PrintNode, ReadFileNode, SubGraphNode,
        VisualizeNode, WaitNode,
    },
    value::{BaseType, Value, ValueType},
};

#[test]
fn project_creation() // @TODO, move this into a different file
{
    let _ = empower_engine::project::Project::new();
}

#[test]
fn entry_graph_exist() {
    let mut project = empower_engine::project::Project::new();
    let _ = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();
}

#[test]
fn add_connection_works() {
    let mut project = empower_engine::project::Project::new();
    let entry_node_graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_id);
    let print_node_handle = entry_node_graph.add_node(PrintNode, None);

    let _ = entry_node_graph.add_connection(
        &start_node_handle.output_port_ids[0],
        &print_node_handle.input_port_ids[0],
    );
}

#[test]
fn refreshing_image_node_updates_its_output_port() {
    let mut project = empower_engine::project::Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();
    let image = graph.add_node(ImageNode::new(), None);
    let visualize = graph.add_node(VisualizeNode, None);

    graph.nodes.get_mut(&image.node_id).unwrap().kind = Box::new(ImageNode::from(0));
    graph.refresh_node(&image.node_id);

    let output_id = graph.nodes.get(&image.node_id).unwrap().output_port_ids[0];
    assert_eq!(
        graph.ports.get(&output_id).unwrap().value,
        Some(Value::Image(Some(0)))
    );
    graph
        .add_connection(&output_id, &visualize.input_port_ids[1])
        .unwrap();

    graph.nodes.get_mut(&image.node_id).unwrap().kind = Box::new(ImageNode::from(1));
    graph.refresh_node(&image.node_id);

    assert_eq!(
        graph.nodes.get(&image.node_id).unwrap().output_port_ids,
        vec![output_id]
    );
    assert_eq!(
        graph.ports.get(&output_id).unwrap().value,
        Some(Value::Image(Some(1)))
    );
    assert_eq!(
        graph.connections_in.get(&visualize.input_port_ids[1]),
        Some(&output_id)
    );

    graph.nodes.get_mut(&image.node_id).unwrap().kind = Box::new(ImageNode::new());
    graph.refresh_node(&image.node_id);

    assert!(
        graph
            .nodes
            .get(&image.node_id)
            .unwrap()
            .output_port_ids
            .is_empty()
    );
    assert!(!graph.ports.contains_key(&output_id));
    assert!(
        !graph
            .connections_in
            .contains_key(&visualize.input_port_ids[1])
    );
    assert!(!graph.connections_out.contains_key(&output_id));
}

#[test]
fn refreshing_list_node_updates_its_input_ports() {
    let mut project = empower_engine::project::Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();
    let list = graph.add_node(ListNode::new(), None);
    let removed_input = list.input_port_ids[1];

    let mut list_node = ListNode::new();
    list_node.size = 1;
    graph.nodes.get_mut(&list.node_id).unwrap().kind = Box::new(list_node);
    graph.refresh_node(&list.node_id);

    assert_eq!(
        graph.nodes.get(&list.node_id).unwrap().input_port_ids,
        vec![list.input_port_ids[0]]
    );
    assert!(!graph.ports.contains_key(&removed_input));

    graph.nodes.get_mut(&list.node_id).unwrap().kind = Box::new(ListNode::new());
    graph.refresh_node(&list.node_id);

    assert_eq!(
        graph.nodes.get(&list.node_id).unwrap().input_port_ids.len(),
        2
    );

    let mut list_node = ListNode::new();
    list_node.value_type = "float".to_string();
    graph.nodes.get_mut(&list.node_id).unwrap().kind = Box::new(list_node);
    graph.refresh_node(&list.node_id);

    for port_id in &graph.nodes.get(&list.node_id).unwrap().input_port_ids {
        assert_eq!(
            graph.ports.get(port_id).unwrap().compatible_types,
            vec![ValueType::single(BaseType::Float)]
        );
    }
    let output_port_id = graph.nodes.get(&list.node_id).unwrap().output_port_ids[0];
    assert_eq!(
        graph.ports.get(&output_port_id).unwrap().compatible_types,
        vec![ValueType::list(BaseType::Float)]
    );
}

#[test]
fn typed_list_ports_enforce_element_type_compatibility() {
    let mut project = empower_engine::project::Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    let list = graph.add_node(ListNode::new(), None);
    let visualize = graph.add_node(VisualizeNode, None);

    // Default ListNode produces list<integer>, which is incompatible with VisualizeNode (list<point2d>).
    assert!(
        graph
            .add_connection(&list.output_port_ids[0], &visualize.input_port_ids[1])
            .is_err()
    );

    // Switching ListNode to point2d produces list<point2d>, which connects cleanly.
    let mut point_list = ListNode::new();
    point_list.value_type = "point2d".to_string();
    graph.nodes.get_mut(&list.node_id).unwrap().kind = Box::new(point_list);
    graph.refresh_node(&list.node_id);

    let list_output = graph.nodes.get(&list.node_id).unwrap().output_port_ids[0];
    graph
        .add_connection(&list_output, &visualize.input_port_ids[1])
        .unwrap();

    // Switching ListNode to float automatically disconnects the now-incompatible wire.
    let mut float_list = ListNode::new();
    float_list.value_type = "float".to_string();
    graph.nodes.get_mut(&list.node_id).unwrap().kind = Box::new(float_list);
    graph.refresh_node(&list.node_id);

    assert!(
        !graph
            .connections_in
            .contains_key(&visualize.input_port_ids[1])
    );
}

#[test]
fn custom_port_default_values_are_preserved() {
    let mut graph = empower_engine::node_graph::NodeGraph::new("defaults");
    let wait = graph.add_node(WaitNode, None);
    let ranged_loop = graph.add_node(LoopNode::ranged(), None);

    assert_eq!(
        graph.ports[&wait.input_port_ids[1]].value,
        Some(Value::Float(1.0))
    );
    assert_eq!(
        graph.ports[&ranged_loop.input_port_ids[1]].value,
        Some(Value::Integer(0))
    );
    assert_eq!(
        graph.ports[&ranged_loop.input_port_ids[2]].value,
        Some(Value::Integer(1))
    );
    assert_eq!(
        graph.ports[&ranged_loop.input_port_ids[3]].value,
        Some(Value::Integer(10))
    );

    // Editing an input port's value still matches the port's type definition.
    graph
        .set_port_value(ranged_loop.input_port_ids[3], Value::Integer(25))
        .unwrap();
    let expected_inputs = graph.nodes[&ranged_loop.node_id]
        .kind
        .input_port_definitions();
    assert!(graph.ports[&ranged_loop.input_port_ids[3]].matches_definition(&expected_inputs[3]));
}

#[test]
fn port_type_resolution_handles_duplicates_and_ambiguity() {
    use empower_engine::node_graph::port::PortDefinition;
    use empower_engine::node_graph::{NodeId, Port, PortId};

    let duplicated_image_output = Port::new(
        PortId::from_raw(1),
        NodeId::from_raw(1),
        PortDefinition::new_output_data_port(
            "image".to_string(),
            vec![
                ValueType::single(BaseType::Image),
                ValueType::single(BaseType::Image),
            ],
        ),
    );
    let ambiguous_output = Port::new(
        PortId::from_raw(2),
        NodeId::from_raw(1),
        PortDefinition::new_output_data_port(
            "ambiguous".to_string(),
            vec![
                ValueType::single(BaseType::Image),
                ValueType::single(BaseType::MathFunction),
            ],
        ),
    );
    let visualize_input = Port::new(
        PortId::from_raw(3),
        NodeId::from_raw(2),
        PortDefinition::new_input_data_port(
            "value".to_string(),
            vec![
                ValueType::single(BaseType::Image),
                ValueType::single(BaseType::MathFunction),
                ValueType::list(BaseType::Point2d),
            ],
        ),
    );
    let image_only_input = Port::new(
        PortId::from_raw(4),
        NodeId::from_raw(3),
        PortDefinition::new_input_data_port(
            "image".to_string(),
            vec![ValueType::single(BaseType::Image)],
        ),
    );

    assert_eq!(
        duplicated_image_output.single_compatible_type(),
        Some(ValueType::single(BaseType::Image))
    );
    assert_eq!(ambiguous_output.single_compatible_type(), None);
    assert_eq!(
        duplicated_image_output.resolved_connection_type(&visualize_input),
        Some(ValueType::single(BaseType::Image))
    );
    assert_eq!(
        ambiguous_output.resolved_connection_type(&visualize_input),
        None
    );
    assert_eq!(
        ambiguous_output.resolved_connection_type(&image_only_input),
        Some(ValueType::single(BaseType::Image))
    );
}

#[test]
fn refreshing_loop_node_updates_its_ports() {
    let mut project = empower_engine::project::Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();
    let loop_node = graph.add_node(LoopNode::forever(), None);

    graph.nodes.get_mut(&loop_node.node_id).unwrap().kind = Box::new(LoopNode::ranged());
    graph.refresh_node(&loop_node.node_id);

    let node = graph.nodes.get(&loop_node.node_id).unwrap();
    assert_eq!(node.input_port_ids.len(), 4);
    assert_eq!(node.output_port_ids.len(), 3);

    graph.nodes.get_mut(&loop_node.node_id).unwrap().kind = Box::new(LoopNode::forever());
    graph.refresh_node(&loop_node.node_id);

    let node = graph.nodes.get(&loop_node.node_id).unwrap();
    assert_eq!(node.input_port_ids.len(), 1);
    assert_eq!(node.output_port_ids.len(), 1);
}

#[test]
fn refreshing_subgraph_node_updates_its_ports() {
    let mut project = empower_engine::project::Project::new();
    let graph_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "function")
        .unwrap();
    let subgraph_node =
        SubGraphNode::from(graph_id, project.assets.get_node_graph(&graph_id).unwrap());

    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();
    let subgraph = graph.add_node(SubGraphNode::new(), None);

    graph.nodes.get_mut(&subgraph.node_id).unwrap().kind = Box::new(subgraph_node);
    graph.refresh_node(&subgraph.node_id);
    assert_eq!(
        graph
            .nodes
            .get(&subgraph.node_id)
            .unwrap()
            .input_port_ids
            .len(),
        1
    );

    graph.nodes.get_mut(&subgraph.node_id).unwrap().kind = Box::new(SubGraphNode::new());
    graph.refresh_node(&subgraph.node_id);
    assert!(
        graph
            .nodes
            .get(&subgraph.node_id)
            .unwrap()
            .input_port_ids
            .is_empty()
    );
}

#[test]
fn node_kinds_can_be_saved_and_copied() {
    let mut graph = empower_engine::node_graph::NodeGraph::new("test");
    graph.add_node(PrintNode, None);
    graph.add_node(BranchNode, None);
    graph.add_node(LoopNode::ranged(), None);
    graph.add_node(WaitNode, None);
    let list = graph.add_node(ListNode::new(), None);
    graph.add_node(ImageNode::new(), None);
    graph.add_node(VisualizeNode, None);
    graph.add_node(SubGraphNode::new(), None);
    graph.add_node(ReadFileNode::asset(None), None);

    let loaded = empower_engine::node_graph::NodeGraph::from_json(&graph.to_json()).unwrap();
    for (key, node) in &graph.nodes {
        assert_eq!(loaded.nodes[key].kind.name(), node.kind.name());
    }

    let mut copied = graph.nodes[&list.node_id].clone();
    copied
        .kind
        .as_mut()
        .as_any_mut()
        .downcast_mut::<ListNode>()
        .unwrap()
        .size = 5;
    let original = graph.nodes[&list.node_id]
        .kind
        .as_ref()
        .as_any()
        .downcast_ref::<ListNode>()
        .unwrap();
    assert_eq!(original.size, 2);
}
