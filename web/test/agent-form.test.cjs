const test = require('node:test');
const assert = require('node:assert/strict');
const { serialize } = require('../assets/agent-form.js');
const profile = { temperature: 0.35, top_p: 0.82, max_tokens: 1200, frequency_penalty: 0.15, presence_penalty: 0.25, reasoning_effort: 'low' };

test('agent fully inherits profile', () => {
  const result = serialize(profile, {}, [], false);
  assert.equal(result.parameters, null);
  assert.deepEqual(result.parameter_overrides, []);
  assert.equal(result.parameters_explicit, false);
});
test('single temperature override', () => {
  const result = serialize(profile, { temperature: 0.7 }, ['temperature'], false);
  assert.deepEqual(result.parameter_overrides, ['temperature']);
  assert.equal(result.parameters.temperature, 0.7);
  assert.equal(result.parameters.top_p, 0.82);
});
test('multiple overrides preserve inherited fields', () => {
  const result = serialize(profile, { temperature: 0.7, max_tokens: 500 }, ['temperature', 'max_tokens'], false);
  assert.deepEqual(result.parameter_overrides, ['temperature', 'max_tokens']);
  assert.equal(result.parameters.max_tokens, 500);
  assert.equal(result.parameters.presence_penalty, 0.25);
});
test('returning to inheritance clears overrides', () => {
  const result = serialize(profile, {}, [], false);
  assert.equal(result.parameter_overrides.length, 0);
  assert.equal(result.parameters_explicit, false);
});
test('legacy explicit agent remains all explicit', () => {
  const result = serialize(profile, { temperature: 0.4 }, [], true);
  assert.equal(result.parameters_explicit, true);
  assert.equal(result.parameter_overrides.length, 6);
});
test('profile change keeps explicit temperature', () => {
  const next = { ...profile, top_p: 0.5 };
  const result = serialize(next, { temperature: 0.9 }, ['temperature'], false);
  assert.deepEqual(result.parameter_overrides, ['temperature']);
  assert.equal(result.parameters.temperature, 0.9);
  assert.equal(result.parameters.top_p, 0.5);
});
