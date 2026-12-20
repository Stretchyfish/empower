use std::collections::{HashMap, HashSet, VecDeque};

use crate::assets::AssetId;
use crate::assets::LoadedAssets;
use crate::compiler::compile_meta::InstructionGraphTraces;

use super::CompileMeta;
use super::CompiledGraph;
use super::Program;

pub struct CompilerContext {
    graphs_to_compile: VecDeque<AssetId>,
    queued_graphs: HashSet<AssetId>,
    assets_to_load: Vec<AssetId>,
    compiled_graphs: HashMap<AssetId, CompiledGraph>,

    meta: Option<CompileMeta>,
}

impl CompilerContext {
    pub fn new_with_graph_to_compile(entry_graph: AssetId, traced: bool) -> Self {
        Self {
            graphs_to_compile: VecDeque::from(vec![entry_graph]),
            queued_graphs: HashSet::from([entry_graph]),
            assets_to_load: Vec::new(),
            compiled_graphs: HashMap::new(),

            meta: if traced {
                Some(CompileMeta::new())
            } else {
                None
            },
        }
    }

    pub fn get_next_graph_to_compile(&mut self) -> Option<AssetId> {
        self.graphs_to_compile.pop_front()
    }

    pub fn add_more_graphs_to_build(&mut self, graph_ids: &[AssetId]) {
        for &graph_id in graph_ids {
            if self.queued_graphs.insert(graph_id) {
                self.graphs_to_compile.push_back(graph_id);
            }
        }
    }

    pub fn add_compiled_graph(&mut self, graph_id: AssetId, graph: CompiledGraph) {
        self.compiled_graphs.insert(graph_id, graph);
    }

    pub fn add_traced_data(&mut self, graph_id: AssetId, trace: InstructionGraphTraces) {
        if self.meta.is_none() {
            return;
        }

        self.meta.as_mut().unwrap().trace.insert(graph_id, trace);
    }

    pub fn get_program(&self, entry_graph: AssetId, assets: LoadedAssets) -> Program {
        Program {
            entry_graph_id: entry_graph,
            compiled_graphs: self.compiled_graphs.clone(),
            loaded_assets: assets,
        }
    }

    pub fn add_assets_to_load(&mut self, asset_ids: Vec<AssetId>) {
        self.assets_to_load.extend(asset_ids);
    }

    pub fn get_assets_to_load(&self) -> &Vec<AssetId> {
        &self.assets_to_load
    }

    pub fn get_meta(&self) -> Option<CompileMeta> {
        self.meta.clone()
    }
}
