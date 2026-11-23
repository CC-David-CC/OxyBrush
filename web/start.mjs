try {
  const bindings = await import('./oxybrush.js');
  await bindings.default();
  window.wasmBindings = bindings;
} catch (error) {
  const loading = document.getElementById('oxybrush_loading');
  loading.textContent = 'OxyBrush could not start. ' + error.message;
  loading.setAttribute('data-start-error', '');
}
