use empower_engine::node_graph::NodeAddress;

use crate::studio_context::{Log, RuntimeNodeError, StudioContext, TerminalEntry};

pub fn show(ui: &mut egui::Ui, studio_context: &mut StudioContext) {
    let mut logs = Vec::new();

    let output = {
        let executor = studio_context.get_executor_mut();

        if executor.is_none() {
            return;
        }

        let executor = executor.as_mut().unwrap();

        if !executor.is_running() {
            studio_context.request_stop_execute();
            return;
        }

        executor.run(Some(ui))
    };

    let trace_instruction = |graph_id, instruction_address| -> Option<NodeAddress> {
        let meta = studio_context
            .get_compile_result()
            .as_ref()?
            .meta
            .as_ref()?;
        let node_key = meta.trace.get(&graph_id)?.get(&instruction_address)?;
        Some(NodeAddress {
            graph_id,
            node_key: *node_key,
        })
    };

    let nodes_executed: Vec<NodeAddress> = output
        .execute_units
        .iter()
        .filter_map(|unit| {
            let address = trace_instruction(unit.graph_id, unit.instruction_address);
            if address.is_none() && studio_context.get_compile_result().is_some() {
                logs.push(Log::warning(
                    format!(
                        "Execution space tried and failed to trace instruction {} to a node key",
                        unit.instruction_address
                    )
                    .as_str(),
                ));
            }
            address
        })
        .collect();

    let runtime_error_info = output.error.map(|error| {
        let node_address = trace_instruction(error.graph_id, error.instruction_address);
        (error, node_address)
    });

    let highlight_nodes = studio_context
        .get_executor_settings()
        .artificial_delay
        .is_some();

    {
        let cache = studio_context.get_cache_mut();
        cache
            .session
            .outputs
            .extend(output.outputs.into_iter().map(TerminalEntry::Output));

        if let Some((ref error, ref node_address)) = runtime_error_info {
            cache.session.debug_highlighted_nodes.clear();
            cache.session.runtime_error = Some(RuntimeNodeError {
                node_address: node_address.clone(),
                message: error.message.clone(),
            });
            cache.session.outputs.push(TerminalEntry::Error(format!(
                "Runtime error: {}",
                error.message
            )));
        } else if highlight_nodes {
            cache.session.debug_highlighted_nodes = nodes_executed;
        }
    }

    if let Some((error, _)) = runtime_error_info {
        logs.push(Log::warning(
            format!("Runtime error: {}", error.message).as_str(),
        ));
        studio_context.request_add_or_focus_graph_viewport(error.graph_id);
        studio_context.request_stop_execute();
    }

    for log in logs {
        studio_context.add_log(log);
    }
}
