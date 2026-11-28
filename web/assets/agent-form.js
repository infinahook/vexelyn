(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  else root.AgentModelForm = factory();
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  const FIELDS = ['temperature', 'top_p', 'max_tokens', 'frequency_penalty', 'presence_penalty', 'reasoning_effort'];
  const DEFAULTS = { temperature: 0.3, top_p: 1, max_tokens: 4096, frequency_penalty: 0, presence_penalty: 0, reasoning_effort: null };
  function serialize(profileParameters, values, overrides, legacyExplicit) {
    const explicit = (overrides || []).filter((name) => FIELDS.includes(name));
    const legacy = !!legacyExplicit && explicit.length === 0;
    const effective = { ...DEFAULTS, ...(profileParameters || {}), ...(values || {}) };
    const output = {
      parameter_overrides: legacy ? FIELDS.slice() : explicit,
      parameters_explicit: legacy || explicit.length > 0,
    };
    output.parameters = output.parameters_explicit ? effective : null;
    return output;
  }
  return { FIELDS, DEFAULTS, serialize };
});
