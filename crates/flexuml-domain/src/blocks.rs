//! The block library: ready fragments of a diagram that are dropped into a
//! drawing. A block only uses kinds, props and style keys the diagram kind
//! already has.

use std::sync::OnceLock;

use crate::catalog::DiagramKind;
use crate::layout::{auto_layout, LayoutDirection, LayoutOptions};
use crate::model::{Diagram, Element, Relationship};

/// A fragment with positions relative to 0,0.
#[derive(Debug, Clone)]
pub struct Block {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// Diagram kinds the block fits.
    pub diagrams: &'static [DiagramKind],
    pub elements: Vec<Element>,
    pub relationships: Vec<Relationship>,
}

const NEURAL: &[DiagramKind] = &[DiagramKind::NeuralArchitecture];

/// Every block, grouped as the palette shows them.
pub fn blocks() -> &'static [Block] {
    static BLOCKS: OnceLock<Vec<Block>> = OnceLock::new();
    BLOCKS.get_or_init(|| {
        let mut blocks: Vec<Block> = SINGLE.iter().flat_map(singles).collect();
        blocks.extend(composites());
        blocks
    })
}

/// id, label, kind, name, props as `key=value` separated by `;`.
type Single = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const CONVOLUTION: &[Single] = &[
    (
        "conv_1d",
        "Conv 1D",
        "nn_conv",
        "Conv 1D",
        "params=k=3, s=1",
    ),
    (
        "conv_2d",
        "Conv 2D",
        "nn_conv",
        "Conv 2D",
        "params=3×3, s=1",
    ),
    (
        "conv_3d",
        "Conv 3D",
        "nn_conv",
        "Conv 3D",
        "params=3×3×3, s=1",
    ),
    (
        "conv_transposed",
        "Transposed convolution",
        "nn_upsample",
        "ConvT",
        "params=2×2, s=2",
    ),
    (
        "conv_depthwise",
        "Depthwise separable convolution",
        "nn_conv",
        "DW Conv",
        "params=3×3 + 1×1",
    ),
    (
        "conv_dilated",
        "Dilated convolution",
        "nn_conv",
        "Dilated Conv",
        "params=3×3, d=2",
    ),
    (
        "conv_deformable",
        "Deformable convolution",
        "nn_conv",
        "Deform. Conv",
        "params=3×3",
    ),
    ("conv_1x1", "1×1 convolution", "nn_conv", "1×1 Conv", ""),
    (
        "patch_embedding",
        "Patch embedding",
        "nn_conv",
        "Patch Embed",
        "params=16×16, s=16",
    ),
];

const POOLING: &[Single] = &[
    ("max_pool", "Max pool", "nn_pool", "MaxPool", "params=2×2"),
    (
        "average_pool",
        "Average pool",
        "nn_pool",
        "AvgPool",
        "params=2×2",
    ),
    (
        "global_average_pool",
        "Global average pool",
        "nn_pool",
        "GAP",
        "",
    ),
    (
        "adaptive_pool",
        "Adaptive pool",
        "nn_pool",
        "AdaPool",
        "params=7×7",
    ),
    (
        "upsample",
        "Upsample",
        "nn_upsample",
        "Upsample",
        "params=×2",
    ),
    (
        "pixel_shuffle",
        "Pixel shuffle",
        "nn_module",
        "Pixel Shuffle",
        "params=r=2",
    ),
    ("flatten", "Flatten", "nn_module", "Flatten", ""),
    ("reshape", "Reshape", "nn_module", "Reshape", ""),
    ("permute", "Permute", "nn_module", "Permute", ""),
    ("crop", "Crop", "nn_module", "Crop", ""),
    ("pad", "Pad", "nn_module", "Pad", ""),
    ("split", "Split", "nn_op", "", "op=split"),
    ("concat", "Concat", "nn_op", "", "op=concat"),
];

const ATTENTION: &[Single] = &[
    (
        "self_attention",
        "Self-attention",
        "nn_attention",
        "Self-Attention",
        "",
    ),
    (
        "multi_head_attention",
        "Multi-head attention",
        "nn_attention",
        "Multi-Head Attention",
        "params=h=8",
    ),
    (
        "cross_attention",
        "Cross-attention",
        "nn_attention",
        "Cross-Attention",
        "",
    ),
    (
        "masked_attention",
        "Masked attention",
        "nn_attention",
        "Masked Attention",
        "params=causal",
    ),
    (
        "grouped_query_attention",
        "Grouped-query attention",
        "nn_attention",
        "GQA",
        "params=h=32, kv=8",
    ),
    (
        "windowed_attention",
        "Windowed attention",
        "nn_attention",
        "Window Attention",
        "params=7×7",
    ),
    (
        "linear_attention",
        "Linear attention",
        "nn_attention",
        "Linear Attention",
        "params=O(n)",
    ),
];

const SEQUENCE: &[Single] = &[
    ("rnn", "RNN", "nn_recurrent", "RNN", "params=h=256"),
    ("lstm", "LSTM", "nn_recurrent", "LSTM", "params=h=256"),
    ("gru", "GRU", "nn_recurrent", "GRU", "params=h=256"),
    (
        "bilstm",
        "Bidirectional LSTM",
        "nn_recurrent",
        "BiLSTM",
        "params=h=256",
    ),
    (
        "mamba",
        "State space (Mamba)",
        "nn_recurrent",
        "Mamba",
        "params=d_{state}=16",
    ),
    (
        "causal_conv_1d",
        "1D causal convolution",
        "nn_conv",
        "Causal Conv 1D",
        "params=k=3",
    ),
];

const DENSE: &[Single] = &[
    (
        "linear",
        "Linear",
        "nn_linear",
        "Linear",
        "params=d_{in} → d_{out}",
    ),
    ("mlp", "MLP", "nn_linear", "MLP", "params=d → 4d → d"),
    (
        "swiglu",
        "SwiGLU feed-forward",
        "nn_linear",
        "SwiGLU FFN",
        "params=d → 8d/3 → d",
    ),
    (
        "bottleneck",
        "Bottleneck",
        "nn_linear",
        "Bottleneck",
        "params=d → d/4 → d",
    ),
    (
        "adapter_lora",
        "Adapter / LoRA",
        "nn_module",
        "LoRA",
        "params=r=8",
    ),
    (
        "mixture_of_experts",
        "Mixture of experts",
        "nn_module",
        "MoE",
        "params=8 experts, top-2",
    ),
    ("router", "Router", "nn_module", "Router", "params=top-k"),
];

const NORMALIZATION: &[Single] = &[
    ("batch_norm", "Batch norm", "nn_norm", "BatchNorm", ""),
    ("layer_norm", "Layer norm", "nn_norm", "LayerNorm", ""),
    ("rms_norm", "RMS norm", "nn_norm", "RMSNorm", ""),
    (
        "group_norm",
        "Group norm",
        "nn_norm",
        "GroupNorm",
        "params=G=32",
    ),
    (
        "instance_norm",
        "Instance norm",
        "nn_norm",
        "InstanceNorm",
        "",
    ),
    ("weight_norm", "Weight norm", "nn_norm", "WeightNorm", ""),
    ("dropout", "Dropout", "nn_norm", "Dropout", "params=p=0.1"),
    (
        "drop_path",
        "Drop path",
        "nn_norm",
        "DropPath",
        "params=p=0.1",
    ),
];

const ACTIVATION: &[Single] = &[
    ("relu", "ReLU", "nn_activation", "ReLU", ""),
    ("gelu", "GELU", "nn_activation", "GELU", ""),
    ("silu", "SiLU", "nn_activation", "SiLU", ""),
    ("sigmoid", "Sigmoid", "nn_activation", "Sigmoid", ""),
    ("tanh", "Tanh", "nn_activation", "Tanh", ""),
    ("softmax", "Softmax", "nn_activation", "Softmax", ""),
    (
        "leaky_relu",
        "Leaky ReLU",
        "nn_activation",
        "Leaky ReLU",
        "params=α=0.01",
    ),
];

const EMBEDDING: &[Single] = &[
    (
        "token_embedding",
        "Token embedding",
        "nn_embedding",
        "Token Embed",
        "params=V × d",
    ),
    (
        "positional_encoding",
        "Positional encoding",
        "nn_op",
        "",
        "op=wave",
    ),
    (
        "rotary_embedding",
        "Rotary embedding",
        "nn_embedding",
        "RoPE",
        "",
    ),
    (
        "time_step_embedding",
        "Time step embedding",
        "nn_embedding",
        "Time Embed",
        "params=t",
    ),
    (
        "class_token",
        "Class token",
        "nn_tokens",
        "Class token",
        "cells=[CLS]",
    ),
    (
        "codebook",
        "Codebook (VQ)",
        "nn_embedding",
        "Codebook",
        "params=K × d;shape=cylinder",
    ),
];

const GRAPH: &[Single] = &[
    (
        "graph_conv",
        "Graph convolution",
        "nn_conv",
        "Graph Conv",
        "",
    ),
    (
        "graph_attention",
        "Graph attention",
        "nn_attention",
        "Graph Attention",
        "",
    ),
    (
        "message_passing",
        "Message passing",
        "nn_module",
        "Message Passing",
        "",
    ),
    ("readout", "Readout", "nn_pool", "Readout", ""),
];

const GENERATIVE: &[Single] = &[
    ("noise", "Noise", "nn_data", "Noise", "params=ε ~ N(0, I)"),
    ("sampling_z", "Sampling z", "nn_op", "", "op=sample"),
    (
        "mean_variance",
        "Mean and variance",
        "nn_linear",
        "μ, σ",
        "",
    ),
    (
        "denoiser",
        "Denoiser",
        "nn_module",
        "Denoiser",
        "params=ε_{θ}(x_{t}, t)",
    ),
    (
        "discriminator",
        "Discriminator",
        "nn_pool",
        "Disc.",
        "params=D(x)",
    ),
    (
        "generator",
        "Generator",
        "nn_upsample",
        "Gen.",
        "params=G(z)",
    ),
    (
        "noise_scheduler",
        "Noise scheduler",
        "nn_module",
        "Scheduler",
        "params=β_{t}",
    ),
];

const DATA: &[Single] = &[
    (
        "data_image",
        "Image",
        "nn_tensor",
        "Image",
        "look=sheets;count=3;dims=3×224×224",
    ),
    ("data_text", "Text", "nn_tokens", "Text", ""),
    ("data_audio", "Audio", "nn_data", "Audio", "dims=1×T"),
    (
        "data_video",
        "Video",
        "nn_tensor",
        "Video",
        "look=sheets;count=6;dims=T×3×H×W",
    ),
    (
        "data_point_cloud",
        "Point cloud",
        "nn_data",
        "Point cloud",
        "dims=N×3",
    ),
    ("data_graph", "Graph", "nn_data", "Graph", "dims=(V, E)"),
    ("data_labels", "Labels", "nn_data", "Labels", "dims=y"),
    (
        "data_prediction",
        "Prediction",
        "nn_data",
        "Prediction",
        "dims=ŷ",
    ),
];

const LOSS: &[Single] = &[
    (
        "cross_entropy",
        "Cross entropy",
        "nn_loss",
        "\\mathcal{L}_{CE}",
        "",
    ),
    ("mse", "MSE", "nn_loss", "\\mathcal{L}_{MSE}", ""),
    ("l1", "L1", "nn_loss", "\\mathcal{L}_{1}", ""),
    (
        "kl_divergence",
        "KL divergence",
        "nn_loss",
        "\\mathcal{L}_{KL}",
        "",
    ),
    (
        "contrastive",
        "Contrastive",
        "nn_loss",
        "\\mathcal{L}_{NCE}",
        "",
    ),
    (
        "adversarial",
        "Adversarial",
        "nn_loss",
        "\\mathcal{L}_{GAN}",
        "",
    ),
    (
        "perceptual",
        "Perceptual",
        "nn_loss",
        "\\mathcal{L}_{perc}",
        "",
    ),
    (
        "total_loss",
        "Total loss",
        "nn_loss",
        "\\mathcal{L}",
        "params=total",
    ),
];

const HEADS: &[Single] = &[
    (
        "head_classification",
        "Classification head",
        "nn_linear",
        "Class Head",
        "params=d → C",
    ),
    (
        "head_detection",
        "Detection head",
        "nn_module",
        "Detect Head",
        "params=boxes, classes",
    ),
    (
        "head_segmentation",
        "Segmentation head",
        "nn_module",
        "Seg Head",
        "params=C×H×W",
    ),
    (
        "head_language_model",
        "Language model head",
        "nn_linear",
        "LM Head",
        "params=d → V",
    ),
];

const SINGLE: &[(&str, &[Single])] = &[
    ("Convolution", CONVOLUTION),
    ("Pooling and shape", POOLING),
    ("Attention", ATTENTION),
    ("Sequence", SEQUENCE),
    ("Dense and gating", DENSE),
    ("Normalization and regularization", NORMALIZATION),
    ("Activation", ACTIVATION),
    ("Embedding", EMBEDDING),
    ("Graph and geometric", GRAPH),
    ("Generative", GENERATIVE),
    ("Data", DATA),
    ("Loss", LOSS),
    ("Heads", HEADS),
];

fn element(id: &str, kind: &str, name: &str, props: &str) -> Element {
    let mut el = Element::with_catalog_size(id, kind, name, 0.0, 0.0);
    for entry in props.split(';') {
        if let Some((key, value)) = entry.split_once('=') {
            el.props.insert(key.to_owned(), value.to_owned());
        }
    }
    el
}

fn singles(group: &(&'static str, &'static [Single])) -> impl Iterator<Item = Block> {
    let (group, list) = *group;
    list.iter()
        .map(move |&(id, label, kind, name, props)| Block {
            id,
            label,
            group,
            diagrams: NEURAL,
            elements: vec![element(id, kind, name, props)],
            relationships: Vec::new(),
        })
}

/// A composite block being written: `id kind name [props]` elements and
/// `from to` lines.
struct Sketch {
    elements: Vec<Element>,
    relationships: Vec<Relationship>,
}

impl Sketch {
    fn new(nodes: &[(&str, &str, &str, &str)]) -> Self {
        Self {
            elements: nodes
                .iter()
                .map(|(id, kind, name, props)| element(id, kind, name, props))
                .collect(),
            relationships: Vec::new(),
        }
    }

    fn lines(mut self, kind: &str, pairs: &[(&str, &str)]) -> Self {
        for (from, to) in pairs {
            let id = format!("r{}", self.relationships.len() + 1);
            self.relationships
                .push(Relationship::new(id, kind, *from, *to));
        }
        self
    }

    fn chain(self, ids: &[&str]) -> Self {
        let pairs: Vec<(&str, &str)> = ids.windows(2).map(|p| (p[0], p[1])).collect();
        self.lines("nn_flow", &pairs)
    }

    fn flow(self, pairs: &[(&str, &str)]) -> Self {
        self.lines("nn_flow", pairs)
    }

    fn skip(self, pairs: &[(&str, &str)]) -> Self {
        self.lines("nn_skip", pairs)
    }

    /// Puts every element into a titled block.
    fn group(mut self, name: &str, repeat: &str) -> Self {
        let mut group = element("group", "nn_group", name, "");
        if !repeat.is_empty() {
            group.props.insert("repeat".to_owned(), repeat.to_owned());
        }
        for el in &mut self.elements {
            el.parent = Some("group".to_owned());
        }
        self.elements.push(group);
        self
    }

    /// Lays the fragment out and moves it to 0,0.
    fn block(self, id: &'static str, label: &'static str) -> Block {
        let diagram = Diagram::new(DiagramKind::NeuralArchitecture, label)
            .with_elements(self.elements)
            .with_relationships(self.relationships);
        let mut laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let points = laid.relationships.iter().flat_map(|r| &r.waypoints);
        let (x, y) = laid
            .elements
            .iter()
            .map(|el| (el.x, el.y))
            .chain(points.map(|p| (p.x, p.y)))
            .fold((f64::MAX, f64::MAX), |(x, y), (a, b)| (x.min(a), y.min(b)));
        for el in &mut laid.elements {
            el.x -= x;
            el.y -= y;
        }
        for point in laid.relationships.iter_mut().flat_map(|r| &mut r.waypoints) {
            point.x -= x;
            point.y -= y;
        }
        Block {
            id,
            label,
            group: "Composite",
            diagrams: NEURAL,
            elements: laid.elements,
            relationships: laid.relationships,
        }
    }
}

/// The input point of a block, where its skips start.
const INPUT: (&str, &str, &str, &str) = ("in", "nn_op", "", "op=split");

fn composites() -> Vec<Block> {
    let add = |id| (id, "nn_op", "", "op=add");
    let norm = |id| (id, "nn_norm", "LayerNorm", "");
    let conv = |id| (id, "nn_conv", "Conv", "params=3×3");
    let bn = |id| (id, "nn_norm", "BatchNorm", "");
    let relu = |id| (id, "nn_activation", "ReLU", "");
    let one = |id| (id, "nn_conv", "1×1 Conv", "");
    let sigma = |id| (id, "nn_op", "", "op=sigmoid");
    let times = |id| (id, "nn_op", "", "op=hadamard");

    let encoder = Sketch::new(&[
        INPUT,
        norm("n1"),
        ("attn", "nn_attention", "Self-Attention", ""),
        add("a1"),
        norm("n2"),
        ("mlp", "nn_linear", "MLP", "params=d → 4d → d"),
        add("a2"),
    ])
    .chain(&["in", "n1", "attn", "a1", "n2", "mlp", "a2"])
    .skip(&[("in", "a1"), ("a1", "a2")])
    .group("Transformer encoder block", "N")
    .block(
        "transformer_encoder",
        "Transformer encoder block (pre-norm)",
    );

    let decoder = Sketch::new(&[
        INPUT,
        norm("n1"),
        ("self", "nn_attention", "Masked Self-Attention", ""),
        add("a1"),
        norm("n2"),
        ("cross", "nn_attention", "Cross-Attention", ""),
        add("a2"),
        norm("n3"),
        ("mlp", "nn_linear", "MLP", "params=d → 4d → d"),
        add("a3"),
    ])
    .chain(&[
        "in", "n1", "self", "a1", "n2", "cross", "a2", "n3", "mlp", "a3",
    ])
    .skip(&[("in", "a1"), ("a1", "a2"), ("a2", "a3")])
    .group("Transformer decoder block", "N");
    let mut decoder = decoder;
    decoder
        .elements
        .push(element("memory", "nn_data", "Encoder output", ""));
    let decoder = decoder.lines("nn_condition", &[("memory", "cross")]).block(
        "transformer_decoder",
        "Transformer decoder block with cross attention",
    );

    let residual = Sketch::new(&[
        INPUT,
        conv("c1"),
        bn("b1"),
        relu("r1"),
        conv("c2"),
        bn("b2"),
        add("a"),
        relu("r2"),
    ])
    .chain(&["in", "c1", "b1", "r1", "c2", "b2", "a", "r2"])
    .skip(&[("in", "a")])
    .group("Residual block", "")
    .block("residual_block", "Residual block");

    let bottleneck = Sketch::new(&[
        INPUT,
        one("c1"),
        relu("r1"),
        conv("c2"),
        relu("r2"),
        one("c3"),
        add("a"),
        relu("r3"),
    ])
    .chain(&["in", "c1", "r1", "c2", "r2", "c3", "a", "r3"])
    .skip(&[("in", "a")])
    .group("Bottleneck block", "")
    .block("bottleneck_residual_block", "Bottleneck residual block");

    let dense = Sketch::new(&[
        INPUT,
        conv("c1"),
        ("k1", "nn_op", "", "op=concat"),
        conv("c2"),
        ("k2", "nn_op", "", "op=concat"),
        conv("c3"),
        ("k3", "nn_op", "", "op=concat"),
    ])
    .chain(&["in", "c1", "k1", "c2", "k2", "c3", "k3"])
    .skip(&[("in", "k1"), ("k1", "k2"), ("k2", "k3")])
    .group("Dense block", "")
    .block("dense_block", "Dense block");

    let squeeze = Sketch::new(&[
        INPUT,
        ("gap", "nn_pool", "GAP", ""),
        ("f1", "nn_linear", "Linear", "params=C → C/r"),
        relu("r"),
        ("f2", "nn_linear", "Linear", "params=C/r → C"),
        ("s", "nn_activation", "Sigmoid", ""),
        ("mul", "nn_op", "", "op=multiply"),
    ])
    .chain(&["in", "gap", "f1", "r", "f2", "s", "mul"])
    .skip(&[("in", "mul")])
    .group("Squeeze and excitation", "")
    .block("squeeze_excitation", "Squeeze and excitation");

    let inception = Sketch::new(&[
        INPUT,
        one("a"),
        one("b1"),
        ("b2", "nn_conv", "3×3 Conv", ""),
        one("c1"),
        ("c2", "nn_conv", "5×5 Conv", ""),
        ("d1", "nn_pool", "MaxPool", ""),
        one("d2"),
        ("out", "nn_op", "", "op=concat"),
    ])
    .flow(&[("in", "a"), ("a", "out")])
    .chain(&["in", "b1", "b2", "out"])
    .chain(&["in", "c1", "c2", "out"])
    .chain(&["in", "d1", "d2", "out"])
    .group("Inception block", "")
    .block("inception_block", "Inception style parallel branches");

    let unet = Sketch::new(&[
        ("enc", "nn_conv", "Conv", "params=3×3;dims=C×H×W"),
        ("down", "nn_pool", "Down", ""),
        ("mid", "nn_conv", "Conv", "params=3×3"),
        ("up", "nn_upsample", "Up", ""),
        ("cat", "nn_op", "", "op=concat"),
        ("dec", "nn_conv", "Conv", "params=3×3"),
    ])
    .chain(&["enc", "down", "mid", "up", "cat", "dec"])
    .skip(&[("enc", "cat")])
    .group("U-Net level", "")
    .block("unet_level", "U-Net level pair");

    // The gates of a cell: each one a branch of the joined input.
    let lstm = Sketch::new(&[
        ("in", "nn_op", "", "op=concat"),
        sigma("forget"),
        sigma("input"),
        ("cand", "nn_activation", "tanh", ""),
        sigma("output"),
        times("keep"),
        times("write"),
        add("state"),
        ("squash", "nn_activation", "tanh", ""),
        times("out"),
    ])
    .flow(&[
        ("in", "forget"),
        ("in", "input"),
        ("in", "cand"),
        ("in", "output"),
        ("forget", "keep"),
        ("input", "write"),
        ("cand", "write"),
        ("keep", "state"),
        ("write", "state"),
        ("state", "squash"),
        ("squash", "out"),
        ("output", "out"),
    ])
    .group("LSTM cell", "")
    .block("lstm_cell", "LSTM cell inside");

    let experts = Sketch::new(&[
        INPUT,
        ("router", "nn_module", "Router", "params=top-k"),
        ("e1", "nn_linear", "Expert 1", ""),
        ("e2", "nn_linear", "Expert 2", ""),
        ("e3", "nn_linear", "Expert n", ""),
        add("sum"),
    ])
    .chain(&["in", "router", "sum"])
    .chain(&["in", "e1", "sum"])
    .chain(&["in", "e2", "sum"])
    .chain(&["in", "e3", "sum"])
    .group("Mixture of experts", "")
    .block("moe_layer", "Mixture of experts layer");

    let neurons = Sketch::new(&[
        ("x", "nn_neurons", "Input", "count=4"),
        ("h", "nn_neurons", "Hidden", "count=6;units=512"),
        ("y", "nn_neurons", "Output", "count=3"),
    ])
    .lines("nn_dense", &[("x", "h"), ("h", "y")])
    .block("mlp_neurons", "MLP with neuron layers");

    let vae = Sketch::new(&[
        ("h", "nn_op", "", "op=split"),
        ("mu", "nn_linear", "μ", ""),
        ("sigma", "nn_linear", "σ", ""),
        ("z", "nn_op", "", "op=sample"),
        ("code", "nn_data", "z", ""),
    ])
    .chain(&["h", "mu", "z", "code"])
    .chain(&["h", "sigma", "z"])
    .group("VAE bottleneck", "")
    .block("vae_bottleneck", "VAE bottleneck");

    let diffusion = Sketch::new(&[
        ("in", "nn_op", "", "op=split"),
        ("net", "nn_module", "Denoiser", "params=ε_{θ}(x_{t}, t)"),
        ("step", "nn_op", "", "op=subtract"),
    ])
    .chain(&["in", "net", "step"])
    .skip(&[("in", "step")])
    .group("Diffusion step", "T")
    .block("diffusion_step", "Diffusion step");

    let lora = Sketch::new(&[
        INPUT,
        ("w", "nn_linear", "Linear W", "state=frozen"),
        ("a", "nn_linear", "A", "params=d → r;state=trainable"),
        ("b", "nn_linear", "B", "params=r → d;state=trainable"),
        add("sum"),
    ])
    .chain(&["in", "w", "sum"])
    .chain(&["in", "a", "b", "sum"])
    .group("LoRA linear", "")
    .block("lora_linear", "LoRA linear");

    vec![
        encoder, decoder, residual, bottleneck, dense, squeeze, inception, unet, lstm, experts,
        neurons, vae, diffusion, lora,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::check_layout;
    use std::collections::BTreeSet;

    fn drawn(block: &Block) -> Diagram {
        Diagram::new(block.diagrams[0], block.label)
            .with_elements(block.elements.clone())
            .with_relationships(block.relationships.clone())
    }

    #[test]
    fn every_block_is_a_clean_diagram() {
        let mut ids = BTreeSet::new();
        let mut failures = Vec::new();
        let options = LayoutOptions {
            count_crossings_as_errors: true,
            // A single block waits to be connected.
            include_isolated: false,
            ..LayoutOptions::default()
        };
        for block in blocks() {
            assert!(ids.insert(block.id), "{} is used twice", block.id);
            let diagram = drawn(block);
            if let Err(issues) = diagram.validate() {
                failures.push(format!("{}: {issues:?}", block.id));
            }
            for warning in diagram.warnings() {
                failures.push(format!("{}: {warning}", block.id));
            }
            for issue in check_layout(&diagram, &options) {
                failures.push(format!("{}: {}", block.id, issue.message));
            }
            let left = block
                .elements
                .iter()
                .map(|el| el.x)
                .fold(f64::MAX, f64::min);
            assert!(left >= -0.5, "{}: {left}", block.id);
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn skips_stay_inside_their_block() {
        for block in blocks() {
            let parent = |id: &str| {
                block
                    .elements
                    .iter()
                    .find(|el| el.id == id)
                    .and_then(|el| el.parent.as_deref())
            };
            for rel in &block.relationships {
                if rel.kind.as_str() == "nn_skip" {
                    assert!(parent(&rel.from).is_some(), "{}", block.id);
                    assert_eq!(parent(&rel.from), parent(&rel.to), "{}", block.id);
                }
            }
        }
    }
}
