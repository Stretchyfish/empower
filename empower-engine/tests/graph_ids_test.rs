use empower_engine::node_graph::{
    NodeGraph, NodeId, PortId,
    node::node_kind::{PrintNode, SequenceNode},
};

#[test]
fn entry_and_subgraphs_allocate_node_and_port_ids_independently() {
    for mut graph in [
        NodeGraph::new_entry_graph(),
        NodeGraph::new_sub_graph("child"),
    ] {
        let start = graph.get_node_handle(graph.start_node_id);
        assert_eq!(start.node_id, NodeId::from_raw(1));
        assert_eq!(start.output_port_ids, [PortId::from_raw(1)]);

        let previous_node = *graph.nodes.keys().max().unwrap();
        let previous_port = *graph.ports.keys().max().unwrap();
        let print = graph.add_node(PrintNode, None);
        assert!(print.node_id > previous_node);
        assert!(print.input_port_ids[0] > previous_port);
        assert_eq!(graph.ports[&print.input_port_ids[0]].node_id, print.node_id);
    }
}

#[test]
fn deleting_the_last_node_and_reloading_does_not_recycle_its_ids() {
    let mut graph = NodeGraph::new_entry_graph();
    let deleted = graph.add_node(PrintNode, None);
    assert!(graph.remove_node(&deleted.node_id));

    let mut loaded = NodeGraph::from_json(&graph.to_json()).unwrap();
    let replacement = loaded.add_node(PrintNode, None);
    assert!(replacement.node_id > deleted.node_id);
    assert!(replacement.input_port_ids[0] > deleted.output_port_ids[0]);
    assert!(!loaded.nodes.contains_key(&deleted.node_id));
    for id in deleted
        .input_port_ids
        .into_iter()
        .chain(deleted.output_port_ids)
    {
        assert!(!loaded.ports.contains_key(&id));
    }
}

#[test]
fn copying_a_node_assigns_fresh_ids_and_preserves_input_connections() {
    let mut graph = NodeGraph::new_entry_graph();
    let source = graph.nodes[&graph.start_node_id].output_port_ids[0];
    let original = graph.add_node(PrintNode, None);
    graph
        .add_connection(&source, &original.input_port_ids[0])
        .unwrap();

    let deleted = graph.add_node(PrintNode, None);
    assert!(graph.remove_node(&deleted.node_id));
    let copy_id = graph.create_node_copy(&original.node_id);
    let copy = graph.get_node_handle(copy_id);
    assert!(copy_id > deleted.node_id);
    for id in copy.input_port_ids.iter().chain(&copy.output_port_ids) {
        assert!(*id > deleted.output_port_ids[0]);
        assert_eq!(graph.ports[id].id, *id);
        assert_eq!(graph.ports[id].node_id, copy_id);
    }
    for input in [original.input_port_ids[0], copy.input_port_ids[0]] {
        assert_eq!(graph.connections_in[&input], source);
        assert!(graph.connections_out[&source].contains(&input));
    }
}

#[test]
fn refreshing_a_node_keeps_surviving_ports_and_retires_removed_ids() {
    let mut graph = NodeGraph::new_entry_graph();
    let mut sequence = SequenceNode::new();
    let original = graph.add_node(sequence.clone(), None);
    let id = original.node_id;
    let removed = original.output_port_ids[1];

    sequence.ports.pop();
    graph.nodes.get_mut(&id).unwrap().kind = Box::new(sequence);
    graph.refresh_node(&id);
    assert!(!graph.ports.contains_key(&removed));

    graph.nodes.get_mut(&id).unwrap().kind = Box::new(SequenceNode::new());
    graph.refresh_node(&id);
    let refreshed = graph.get_node_handle(id);
    assert_eq!(refreshed.input_port_ids, original.input_port_ids);
    assert_eq!(refreshed.output_port_ids[0], original.output_port_ids[0]);
    assert!(refreshed.output_port_ids[1] > removed);
    assert!(!graph.ports.contains_key(&removed));
}

#[test]
fn deserialization_rejects_stale_or_exhausted_counters() {
    let graph = NodeGraph::new_entry_graph();
    for counter in ["next_node_id", "next_port_id"] {
        for value in [0, 1, i32::MAX] {
            let mut json = serde_json::to_value(&graph).unwrap();
            json[counter] = value.into();
            assert!(NodeGraph::from_json(&json.to_string()).is_err());
            assert!(serde_json::from_value::<NodeGraph>(json).is_err());
        }
    }
}
