use empower_engine::{
    assets::{ASSET_FOLDER_ASSET_ID, AssetKind},
    compiler::{CompileSettings, compile},
    executor::{Executor, ExecutorSettings},
    node_graph::{
        NodeGraph, VariableReference,
        node::node_kind::{
            BranchNode, FormulaNode, GetVariableNode, LoopNode, PrintNode, SequenceNode,
            SetVariableNode, SubGraphNode,
        },
        port::PortDefinition,
    },
    project::Project,
    value::{BaseType, Value, ValueType},
};

fn execute_project(project: &mut Project) -> Vec<String> {
    let program = compile(project, &CompileSettings::new())
        .expect("project should compile")
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }
    assert!(
        executor.last_error().is_none(),
        "unexpected runtime error: {:?}",
        executor.last_error()
    );
    outputs
}

#[test]
fn local_variable_default_set_get_and_passthrough_snapshot() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let x_id = graph.add_local_variable(
            "x",
            ValueType::single(BaseType::Integer),
            Some(Value::Integer(5)),
        );

        let start = graph.get_node_handle(graph.start_node_key);
        let get_initial = graph.add_node(
            GetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        let print_initial = graph.add_node(PrintNode, None);

        let set_ten = graph.add_node(
            SetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        graph
            .set_port_value(set_ten.input_port_keys[1], Value::Integer(10))
            .unwrap();

        let set_twenty = graph.add_node(
            SetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        graph
            .set_port_value(set_twenty.input_port_keys[1], Value::Integer(20))
            .unwrap();

        let print_snapshot = graph.add_node(PrintNode, None);
        let get_latest = graph.add_node(
            GetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        let print_latest = graph.add_node(PrintNode, None);

        graph
            .add_connection(
                &start.output_port_keys[0],
                &print_initial.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(
                &get_initial.output_port_keys[0],
                &print_initial.input_port_keys[1],
            )
            .unwrap();

        graph
            .add_connection(
                &print_initial.output_port_keys[0],
                &set_ten.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(&set_ten.output_port_keys[0], &set_twenty.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(
                &set_twenty.output_port_keys[0],
                &print_snapshot.input_port_keys[0],
            )
            .unwrap();
        // Wire from set_ten's pass-through output after set_twenty has already run.
        graph
            .add_connection(
                &set_ten.output_port_keys[1],
                &print_snapshot.input_port_keys[1],
            )
            .unwrap();

        graph
            .add_connection(
                &print_snapshot.output_port_keys[0],
                &print_latest.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(
                &get_latest.output_port_keys[0],
                &print_latest.input_port_keys[1],
            )
            .unwrap();
    }

    assert_eq!(execute_project(&mut project), vec!["5", "10", "20"]);
}

#[test]
fn pure_data_node_reevaluates_after_variable_mutation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let x_id = graph.add_local_variable(
            "x",
            ValueType::single(BaseType::Integer),
            Some(Value::Integer(2)),
        );

        let start = graph.get_node_handle(graph.start_node_key);
        let get_x = graph.add_node(
            GetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        let formula = graph.add_node(FormulaNode::from_expression("a * 2"), None);
        let print_before = graph.add_node(PrintNode, None);
        let set_x = graph.add_node(
            SetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        graph
            .set_port_value(set_x.input_port_keys[1], Value::Integer(10))
            .unwrap();
        let print_after = graph.add_node(PrintNode, None);

        // Single Formula node feeds BOTH Print #1 and Print #2.
        graph
            .add_connection(&get_x.output_port_keys[0], &formula.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(
                &formula.output_port_keys[0],
                &print_before.input_port_keys[1],
            )
            .unwrap();
        graph
            .add_connection(
                &formula.output_port_keys[0],
                &print_after.input_port_keys[1],
            )
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &print_before.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&print_before.output_port_keys[0], &set_x.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&set_x.output_port_keys[0], &print_after.input_port_keys[0])
            .unwrap();
    }

    assert_eq!(execute_project(&mut project), vec!["4.0", "20.0"]);
}

#[test]
fn loop_accumulator_with_local_variable() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let sum_id = graph.add_local_variable(
            "sum",
            ValueType::single(BaseType::Float),
            Some(Value::Float(0.0)),
        );

        let start = graph.get_node_handle(graph.start_node_key);
        let sequence = graph.add_node(SequenceNode::new(), None);
        let loop_node = graph.add_node(LoopNode::ranged(), None);
        graph
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(0))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(5))
            .unwrap();

        let get_sum = graph.add_node(
            GetVariableNode::local(sum_id, ValueType::single(BaseType::Float)),
            None,
        );
        let add_formula = graph.add_node(FormulaNode::from_expression("a + b"), None);
        let set_sum = graph.add_node(
            SetVariableNode::local(sum_id, ValueType::single(BaseType::Float)),
            None,
        );
        let print_sum = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &sequence.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&sequence.output_port_keys[0], &loop_node.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[0], &set_sum.input_port_keys[0])
            .unwrap();

        graph
            .add_connection(
                &get_sum.output_port_keys[0],
                &add_formula.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(
                &loop_node.output_port_keys[2],
                &add_formula.input_port_keys[1],
            )
            .unwrap();
        graph
            .add_connection(
                &add_formula.output_port_keys[0],
                &set_sum.input_port_keys[1],
            )
            .unwrap();

        graph
            .add_connection(&sequence.output_port_keys[1], &print_sum.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&get_sum.output_port_keys[0], &print_sum.input_port_keys[1])
            .unwrap();
    }

    // 0 + 1 + 2 + 3 + 4 = 10.0
    assert_eq!(execute_project(&mut project), vec!["10.0"]);
}

#[test]
fn branch_convergence_with_local_variable() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let label_id = graph.add_local_variable(
            "label",
            ValueType::single(BaseType::Text),
            Some(Value::Text("none".to_string())),
        );

        let start = graph.get_node_handle(graph.start_node_key);
        let sequence = graph.add_node(SequenceNode::new(), None);
        let branch = graph.add_node(BranchNode, None);
        graph
            .set_port_value(branch.input_port_keys[1], Value::Bool(false))
            .unwrap();

        let set_true = graph.add_node(
            SetVariableNode::local(label_id, ValueType::single(BaseType::Text)),
            None,
        );
        graph
            .set_port_value(set_true.input_port_keys[1], Value::Text("Pass".to_string()))
            .unwrap();

        let set_false = graph.add_node(
            SetVariableNode::local(label_id, ValueType::single(BaseType::Text)),
            None,
        );
        graph
            .set_port_value(
                set_false.input_port_keys[1],
                Value::Text("Fail".to_string()),
            )
            .unwrap();

        let get_label = graph.add_node(
            GetVariableNode::local(label_id, ValueType::single(BaseType::Text)),
            None,
        );
        let print_label = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &sequence.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&sequence.output_port_keys[0], &branch.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&branch.output_port_keys[0], &set_true.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&branch.output_port_keys[1], &set_false.input_port_keys[0])
            .unwrap();

        graph
            .add_connection(
                &sequence.output_port_keys[1],
                &print_label.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(
                &get_label.output_port_keys[0],
                &print_label.input_port_keys[1],
            )
            .unwrap();
    }

    assert_eq!(execute_project(&mut project), vec!["Fail"]);
}

#[test]
fn subgraph_local_variables_reset_each_call_frame() {
    let mut project = Project::new();
    let sub_graph_id = project
        .assets
        .create_asset(
            Some(ASSET_FOLDER_ASSET_ID),
            AssetKind::NodeGraph,
            "increment_once",
        )
        .unwrap();

    {
        let sub_graph = project.assets.get_node_graph_mut(&sub_graph_id).unwrap();
        let end_key = sub_graph.end_node_key.unwrap();
        sub_graph
            .nodes
            .get_mut(&end_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<empower_engine::node_graph::node::node_kind::OutputsNode>()
            .unwrap()
            .ports
            .push(PortDefinition::new_input_data_port(
                "result".to_string(),
                vec![ValueType::single(BaseType::Float)],
            ));
        sub_graph.refresh_node(&end_key);

        let count_id = sub_graph.add_local_variable(
            "count",
            ValueType::single(BaseType::Float),
            Some(Value::Float(1.0)),
        );

        let start = sub_graph.get_node_handle(sub_graph.start_node_key);
        let end = sub_graph.get_node_handle(end_key);
        let get_count = sub_graph.add_node(
            GetVariableNode::local(count_id, ValueType::single(BaseType::Float)),
            None,
        );
        let plus_one = sub_graph.add_node(FormulaNode::from_expression("a + 1"), None);
        let set_count = sub_graph.add_node(
            SetVariableNode::local(count_id, ValueType::single(BaseType::Float)),
            None,
        );

        sub_graph
            .add_connection(&start.output_port_keys[0], &set_count.input_port_keys[0])
            .unwrap();
        sub_graph
            .add_connection(&get_count.output_port_keys[0], &plus_one.input_port_keys[0])
            .unwrap();
        sub_graph
            .add_connection(&plus_one.output_port_keys[0], &set_count.input_port_keys[1])
            .unwrap();
        sub_graph
            .add_connection(&set_count.output_port_keys[0], &end.input_port_keys[0])
            .unwrap();
        sub_graph
            .add_connection(&get_count.output_port_keys[0], &end.input_port_keys[1])
            .unwrap();
    }

    let sub_node_template = SubGraphNode::from(
        sub_graph_id,
        project.assets.get_node_graph(&sub_graph_id).unwrap(),
    );

    {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let call_1 = entry.add_node(sub_node_template.clone(), None);
        let print_1 = entry.add_node(PrintNode, None);
        let call_2 = entry.add_node(sub_node_template, None);
        let print_2 = entry.add_node(PrintNode, None);

        entry
            .add_connection(&start.output_port_keys[0], &call_1.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&call_1.output_port_keys[0], &print_1.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&call_1.output_port_keys[1], &print_1.input_port_keys[1])
            .unwrap();
        entry
            .add_connection(&print_1.output_port_keys[0], &call_2.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&call_2.output_port_keys[0], &print_2.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&call_2.output_port_keys[1], &print_2.input_port_keys[1])
            .unwrap();
    }

    // Both calls should start from count = 1.0 and return 2.0.
    assert_eq!(execute_project(&mut project), vec!["2.0", "2.0"]);
}

#[test]
fn variable_type_change_and_removal_sync_nodes_and_connections() {
    let mut graph = NodeGraph::new("test");
    let var_id = graph.add_local_variable("x", ValueType::single(BaseType::Integer), None);

    let get_handle = graph.add_node(
        GetVariableNode::local(var_id, ValueType::single(BaseType::Integer)),
        None,
    );
    let set_handle = graph.add_node(
        SetVariableNode::local(var_id, ValueType::single(BaseType::Integer)),
        None,
    );
    let branch_handle = graph.add_node(BranchNode, None);

    // Connect get(int) -> set(int)
    graph
        .add_connection(
            &get_handle.output_port_keys[0],
            &set_handle.input_port_keys[1],
        )
        .unwrap();

    // Change variable type to Bool: get(bool) and set(bool) stay compatible and keep their wire.
    graph.set_local_variable_type(var_id, ValueType::single(BaseType::Bool));
    let get_after_bool = graph.get_node_handle(get_handle.node_key);
    let set_after_bool = graph.get_node_handle(set_handle.node_key);
    assert_eq!(
        graph
            .ports
            .get(&get_after_bool.output_port_keys[0])
            .unwrap()
            .single_compatible_type(),
        Some(ValueType::single(BaseType::Bool))
    );
    assert_eq!(
        graph.connections_in.get(&set_after_bool.input_port_keys[1]),
        Some(&get_after_bool.output_port_keys[0]),
        "get(x) -> set(x) wire should remain connected when x's type changes"
    );

    // Connect get(bool) -> branch(bool)
    graph
        .add_connection(
            &get_after_bool.output_port_keys[0],
            &branch_handle.input_port_keys[1],
        )
        .unwrap();

    // Change variable type to Text: wire into branch(bool) must be disconnected.
    graph.set_local_variable_type(var_id, ValueType::single(BaseType::Text));
    assert!(
        !graph
            .connections_in
            .contains_key(&branch_handle.input_port_keys[1])
    );

    // Remove variable: referencing nodes clear their selection and drop data ports.
    graph.remove_local_variable(var_id);
    let get_after_remove = graph.get_node_handle(get_handle.node_key);
    let set_after_remove = graph.get_node_handle(set_handle.node_key);
    assert!(get_after_remove.output_port_keys.is_empty());
    assert_eq!(set_after_remove.input_port_keys.len(), 1);
    assert_eq!(set_after_remove.output_port_keys.len(), 1);
}

#[test]
fn compile_errors_for_unselected_or_missing_variable() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let set_unselected = graph.add_node(SetVariableNode::new(), None);
        graph
            .add_connection(
                &start.output_port_keys[0],
                &set_unselected.input_port_keys[0],
            )
            .unwrap();
    }

    let err = compile(&mut project, &CompileSettings::new())
        .err()
        .expect("unselected set variable should fail to compile");
    assert!(
        err.contains("no variable selected"),
        "unexpected error: {err}"
    );

    let mut project_missing = Project::new();
    {
        let graph = project_missing
            .assets
            .get_node_graph_mut(&project_missing.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let mut set_missing = SetVariableNode::local(999, ValueType::single(BaseType::Integer));
        set_missing.variable = Some(VariableReference::local(999));
        let set_handle = graph.add_node(set_missing, None);
        graph
            .add_connection(&start.output_port_keys[0], &set_handle.input_port_keys[0])
            .unwrap();
    }

    let err = compile(&mut project_missing, &CompileSettings::new())
        .err()
        .expect("missing variable reference should fail to compile");
    assert!(
        err.contains("missing local variable"),
        "unexpected error: {err}"
    );
}

#[test]
fn legacy_graph_json_without_variables_deserializes_cleanly() {
    let graph = NodeGraph::new("legacy");
    let mut json_value: serde_json::Value =
        serde_json::from_str(&graph.to_json()).expect("valid json");
    json_value.as_object_mut().unwrap().remove("variables");

    let restored = NodeGraph::from_json(&json_value.to_string())
        .expect("legacy graph without variables field should deserialize");
    assert!(restored.variables.is_empty());
}

#[test]
fn diamond_pure_dependency_reevaluates_cleanly_after_variable_mutation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let x_id = graph.add_local_variable(
            "x",
            ValueType::single(BaseType::Integer),
            Some(Value::Integer(3)),
        );

        let start = graph.get_node_handle(graph.start_node_key);
        let get_x = graph.add_node(
            GetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        let left = graph.add_node(FormulaNode::from_expression("a + 1"), None);
        let right = graph.add_node(FormulaNode::from_expression("a * 10"), None);
        let combine = graph.add_node(FormulaNode::from_expression("a + b"), None);
        let print_before = graph.add_node(PrintNode, None);
        let set_x = graph.add_node(
            SetVariableNode::local(x_id, ValueType::single(BaseType::Integer)),
            None,
        );
        graph
            .set_port_value(set_x.input_port_keys[1], Value::Integer(5))
            .unwrap();
        let print_after = graph.add_node(PrintNode, None);

        graph
            .add_connection(&get_x.output_port_keys[0], &left.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&get_x.output_port_keys[0], &right.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&left.output_port_keys[0], &combine.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&right.output_port_keys[0], &combine.input_port_keys[1])
            .unwrap();
        graph
            .add_connection(
                &combine.output_port_keys[0],
                &print_before.input_port_keys[1],
            )
            .unwrap();
        graph
            .add_connection(
                &combine.output_port_keys[0],
                &print_after.input_port_keys[1],
            )
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &print_before.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&print_before.output_port_keys[0], &set_x.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&set_x.output_port_keys[0], &print_after.input_port_keys[0])
            .unwrap();
    }

    // x=3: (3+1) + (3*10) = 34.0; x=5: (5+1) + (5*10) = 56.0
    assert_eq!(execute_project(&mut project), vec!["34.0", "56.0"]);
}

#[test]
fn create_node_copy_and_variable_switching_preserve_valid_wires() {
    let mut graph = NodeGraph::new("copy_switch");
    let a_id = graph.add_local_variable("a", ValueType::single(BaseType::Integer), None);
    let b_id = graph.add_local_variable("b", ValueType::single(BaseType::Integer), None);
    let c_id = graph.add_local_variable("c", ValueType::single(BaseType::Text), None);

    let get_handle = graph.add_node(
        GetVariableNode::local(a_id, ValueType::single(BaseType::Integer)),
        None,
    );
    let copied_get_key = graph.create_node_copy(&get_handle.node_key);
    let copied_get = graph.get_node_handle(copied_get_key);

    let set_handle = graph.add_node(
        SetVariableNode::local(a_id, ValueType::single(BaseType::Integer)),
        None,
    );
    graph
        .add_connection(
            &copied_get.output_port_keys[0],
            &set_handle.input_port_keys[1],
        )
        .unwrap();

    // Switch copied Get from `a` (int) to `b` (int): wire remains connected.
    graph
        .nodes
        .get_mut(&copied_get_key)
        .unwrap()
        .kind
        .as_any_mut()
        .downcast_mut::<GetVariableNode>()
        .unwrap()
        .variable = Some(VariableReference::local(b_id));
    graph.sync_variable_node(copied_get_key);
    assert!(
        graph
            .connections_in
            .contains_key(&set_handle.input_port_keys[1])
    );

    // Switch copied Get from `b` (int) to `c` (text): incompatible wire disconnects.
    graph
        .nodes
        .get_mut(&copied_get_key)
        .unwrap()
        .kind
        .as_any_mut()
        .downcast_mut::<GetVariableNode>()
        .unwrap()
        .variable = Some(VariableReference::local(c_id));
    graph.sync_variable_node(copied_get_key);
    assert!(
        !graph
            .connections_in
            .contains_key(&set_handle.input_port_keys[1])
    );
}

#[test]
fn get_variable_and_out_of_sync_compile_errors() {
    // 1. GetVariableNode referencing missing local variable.
    let mut project_missing_get = Project::new();
    {
        let graph = project_missing_get
            .assets
            .get_node_graph_mut(&project_missing_get.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let get_missing = graph.add_node(
            GetVariableNode::local(777, ValueType::single(BaseType::Integer)),
            None,
        );
        let print = graph.add_node(PrintNode, None);
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&get_missing.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }
    let err = compile(&mut project_missing_get, &CompileSettings::new())
        .err()
        .expect("missing local variable in GetVariableNode should fail");
    assert!(
        err.contains("missing local variable"),
        "unexpected error: {err}"
    );

    // 2. Out-of-sync cached_value_type on SetVariableNode.
    let mut project_out_of_sync = Project::new();
    {
        let graph = project_out_of_sync
            .assets
            .get_node_graph_mut(&project_out_of_sync.entry_graph)
            .unwrap();
        let var_id = graph.add_local_variable("x", ValueType::single(BaseType::Bool), None);
        let start = graph.get_node_handle(graph.start_node_key);
        let stale_set = graph.add_node(
            SetVariableNode::local(var_id, ValueType::single(BaseType::Integer)),
            None,
        );
        graph
            .add_connection(&start.output_port_keys[0], &stale_set.input_port_keys[0])
            .unwrap();
    }
    let err = compile(&mut project_out_of_sync, &CompileSettings::new())
        .err()
        .expect("out-of-sync SetVariableNode should fail");
    assert!(err.contains("out of sync"), "unexpected error: {err}");
}
