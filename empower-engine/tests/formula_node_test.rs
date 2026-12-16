use empower_engine::{
    compiler::{CompileSettings, Program, compile},
    executor::{Executor, ExecutorSettings},
    node_graph::node::node_kind::{FormulaNode, LoopNode, PrintNode},
    project::Project,
    value::Value,
};

fn run_project_outputs(project: &mut Project) -> Vec<String> {
    let program = compile(project, &CompileSettings::new())
        .expect("project should compile")
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }
    outputs
}

#[test]
fn formula_node_evaluates_mixed_float_and_int_inputs() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("a * 2 + b"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(formula.input_port_keys[0], Value::Integer(3))
            .unwrap();
        graph
            .set_port_value(formula.input_port_keys[1], Value::Float(1.5))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(run_project_outputs(&mut project), vec!["7.5"]);
}

#[test]
fn formula_node_with_multiple_wired_upstream_nodes() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let left = graph.add_node(FormulaNode::from_expression("2 + 3"), None);
        let right = graph.add_node(FormulaNode::from_expression("4 * 5"), None);
        let combined = graph.add_node(FormulaNode::from_expression("x + y"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&left.output_port_keys[0], &combined.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&right.output_port_keys[0], &combined.input_port_keys[1])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&combined.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(run_project_outputs(&mut project), vec!["25.0"]);
}

#[test]
fn formula_node_evaluates_inside_ranged_loop() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let loop_node = graph.add_node(LoopNode::ranged(), None);
        let formula = graph.add_node(FormulaNode::from_expression("x * 2 + 1"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(0))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(3))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &loop_node.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[2], &formula.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(run_project_outputs(&mut project), vec!["1.0", "3.0", "5.0"]);
}

#[test]
fn formula_node_syntax_error_fails_compilation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("1 + * 2"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert!(compile(&mut project, &CompileSettings::new()).is_err());
}

#[test]
fn cyclic_formula_data_dependency_fails_compilation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let first = graph.add_node(FormulaNode::from_expression("a + 1"), None);
        let second = graph.add_node(FormulaNode::from_expression("b + 1"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&first.output_port_keys[0], &second.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&second.output_port_keys[0], &first.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&first.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert!(compile(&mut project, &CompileSettings::new()).is_err());
}

#[test]
fn refreshing_formula_node_preserves_matching_variable_ports_and_handles_incomplete_edits() {
    let mut project = Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    let source = graph.add_node(FormulaNode::from_expression("10"), None);
    let formula = graph.add_node(FormulaNode::from_expression("a + b"), None);
    let port_a = formula.input_port_keys[0];
    let port_b = formula.input_port_keys[1];

    graph
        .add_connection(&source.output_port_keys[0], &port_b)
        .unwrap();
    graph.set_port_value(port_a, Value::Float(42.0)).unwrap();

    // Mid-keystroke invalid expression keeps existing ports and wires intact.
    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        let formula_kind = node
            .kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap();
        formula_kind.expression = "a + b * ".to_string();
    }
    graph.refresh_node(&formula.node_key);
    assert_eq!(
        graph.nodes.get(&formula.node_key).unwrap().input_port_keys,
        vec![port_a, port_b]
    );
    assert_eq!(
        graph.connections_in.get(&port_b),
        Some(&source.output_port_keys[0])
    );

    // Changing `a + b` -> `b + c` preserves `b`'s key and connection, removes `a`, and adds `c`.
    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        let formula_kind = node
            .kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap();
        formula_kind.expression = "b + c".to_string();
    }
    graph.refresh_node(&formula.node_key);

    let updated_inputs = &graph.nodes.get(&formula.node_key).unwrap().input_port_keys;
    assert_eq!(updated_inputs.len(), 2);
    assert_eq!(updated_inputs[0], port_b);
    assert_eq!(graph.ports.get(&updated_inputs[0]).unwrap().name, "b");
    assert_eq!(graph.ports.get(&updated_inputs[1]).unwrap().name, "c");
    assert!(!graph.ports.contains_key(&port_a));
    assert_eq!(
        graph.connections_in.get(&port_b),
        Some(&source.output_port_keys[0])
    );
}

#[test]
fn formula_program_roundtrips_through_json() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("sqrt(16) + 2 ^ 3"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let json = program.to_json();
    let restored = Program::from_json(&json).unwrap();

    let mut executor = Executor::new(restored, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }
    assert_eq!(outputs, vec!["12.0"]);
}
