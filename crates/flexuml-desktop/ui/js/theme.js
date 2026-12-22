// Colour family of each element kind and the colours of user-coloured
// elements. Mirrors flexuml-export/src/theme.rs (a test there compares both).
// The family colours themselves are in styles.css.

export const KIND_FAMILIES = {
  teal: ["interface", "provided_interface", "required_interface", "port", "ai_tool", "nn_pool", "nn_upsample", "nn_linear"],
  violet: ["abstract_class", "stereotype", "metaclass", "ai_model", "nn_attention", "nn_recurrent", "nn_matrix"],
  amber: ["enum", "decision_node", "merge_node", "choice_pseudo", "ai_guardrail", "nn_norm", "nn_activation", "nn_loss"],
  green: ["dfd_data_store", "c4_database", "ai_knowledge_store", "ai_data_source", "ai_memory", "object_node", "dag_input", "dag_output", "nn_tokens", "nn_embedding"],
  slate: ["node", "device", "execution_environment", "artifact", "c4_external_system", "dfd_external_entity", "actor", "actor_lifeline", "nn_data", "nn_neurons", "nn_op", "nn_group", "image"],
};

export function familyOf(el, abstract = false) {
  if (el.kind === "class") {
    const stereo = String(el.stereotype || "").trim().replace(/^«|»$/g, "").trim().toLowerCase();
    if (stereo === "interface") return "teal";
    if (stereo === "enumeration" || stereo === "enum") return "amber";
    if (abstract) return "violet";
  }
  for (const [family, kinds] of Object.entries(KIND_FAMILIES)) {
    if (kinds.includes(el.kind)) return family;
  }
  return "blue";
}

// Custom properties of a user colour. They win over the family class.
export function userPaint(color) {
  return `--k-soft:color-mix(in srgb, ${color} 14%, var(--c-surface));--k-border:${color};--k-line:${color};--k-line-op:1;--k-ink:var(--c-ink)`;
}
