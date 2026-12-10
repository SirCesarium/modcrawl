/**
 * Reports whether the browser can create a WebGL2 context. three.js r163+ dropped
 * WebGL1, so a WebGL2-less browser cannot render the scene and must use the
 * static logo instead. Checking before importing three keeps its console errors
 * out of the page.
 */
export const supportsWebGl2 = (): boolean => {
	try {
		const probe = document.createElement('canvas');

		return Boolean(probe.getContext('webgl2'));
	} catch {
		return false;
	}
};
