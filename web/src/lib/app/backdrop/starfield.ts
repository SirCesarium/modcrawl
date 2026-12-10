export type Rgb = [number, number, number];

export const DEFAULT_STARFIELD_ACCENT: Rgb = [179, 92, 255];

interface Star {
	x: number;
	y: number;
	size: number;
	vx: number;
	vy: number;
	alpha: number;
	phase: number;
	twinkle: number;
	tone: 'accent' | 'tinted' | 'neutral';
	fill: string;
}

const NEUTRAL_COLORS = ['235, 219, 178', '200, 200, 210', '255, 255, 255'];
const MAX_PIXELS = 1_600_000;
const TARGET_FPS = 24;

let activeAccent: Rgb = [...DEFAULT_STARFIELD_ACCENT];
const accentListeners = new Set<(rgb: Rgb) => void>();

/**
 * Updates the target accent color used by active starfields.
 */
export function setStarfieldAccent(rgb: Rgb): void {
	activeAccent = [...rgb];

	for (const listener of accentListeners) {
		listener(activeAccent);
	}
}

/**
 * Subscribes to starfield accent color changes and immediately emits the current accent.
 */
export function subscribeStarfieldAccent(listener: (rgb: Rgb) => void): () => void {
	accentListeners.add(listener);
	listener([...activeAccent]);

	return () => {
		accentListeners.delete(listener);
	};
}

function rgbString(rgb: Rgb): string {
	return `rgb(${Math.round(rgb[0])}, ${Math.round(rgb[1])}, ${Math.round(rgb[2])})`;
}

function blendWithWhite(rgb: Rgb, ratio: number): string {
	const r = rgb[0] * ratio + 255 * (1 - ratio);
	const g = rgb[1] * ratio + 255 * (1 - ratio);
	const b = rgb[2] * ratio + 255 * (1 - ratio);

	return `rgb(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)})`;
}

/**
 * Starts the animated starfield on `canvas`.
 *
 * @returns A handle whose `destroy` method stops the animation loop.
 */
export function createStarfield(canvas: HTMLCanvasElement): { destroy: () => void } {
	const context = canvas.getContext('2d', { desynchronized: true });

	if (!context) return { destroy: () => {} };

	const motion = window.matchMedia('(prefers-reduced-motion: reduce)');

	let width = 0;
	let height = 0;
	let stars: Star[] = [];
	let frame = 0;
	let lastTime = 0;
	let running = false;
	const currentAccent: Rgb = [...activeAccent];
	let targetAccent: Rgb = [...activeAccent];

	const random = (min: number, max: number) => min + Math.random() * (max - min);

	const buildStars = () => {
		const count = Math.max(80, Math.min(380, Math.round((width * height) / 6500)));

		stars = Array.from({ length: count }, () => {
			const roll = Math.random();
			const size = roll > 0.9 ? 3 : roll > 0.65 ? 2 : 1;
			const toneRoll = Math.random();
			const tone: Star['tone'] =
				toneRoll < 0.48 ? 'accent' : toneRoll < 0.78 ? 'tinted' : 'neutral';
			const neutral = NEUTRAL_COLORS[Math.floor(Math.random() * NEUTRAL_COLORS.length)];

			return {
				x: Math.round(Math.random() * width),
				y: Math.round(Math.random() * height),
				size,
				vx: random(-0.1, 0.1),
				vy: random(0.05, 0.18),
				alpha: random(0.4, 0.9),
				phase: random(0, Math.PI * 2),
				twinkle: random(0.004, 0.012),
				tone,
				fill: `rgb(${neutral})`
			};
		});
	};

	let entranceAlpha = 0;

	const draw = (delta: number) => {
		if (entranceAlpha < 1) {
			entranceAlpha = Math.min(1, entranceAlpha + delta * 0.018);
		}

		const lerpFactor = delta === 0 ? 1 : 1 - Math.exp(-0.08 * delta);

		currentAccent[0] += (targetAccent[0] - currentAccent[0]) * lerpFactor;
		currentAccent[1] += (targetAccent[1] - currentAccent[1]) * lerpFactor;
		currentAccent[2] += (targetAccent[2] - currentAccent[2]) * lerpFactor;

		const accentFill = rgbString(currentAccent);
		const tintedFill = blendWithWhite(currentAccent, 0.65);

		context.clearRect(0, 0, width, height);

		for (const star of stars) {
			const alpha = star.alpha * (0.7 + 0.3 * Math.sin(star.phase)) * entranceAlpha;

			context.globalAlpha = alpha;
			context.fillStyle =
				star.tone === 'accent' ? accentFill : star.tone === 'tinted' ? tintedFill : star.fill;
			context.fillRect(Math.round(star.x), Math.round(star.y), star.size, star.size);

			star.x += star.vx * delta;
			star.y += star.vy * delta;
			star.phase += star.twinkle * delta;

			if (star.x < -2) star.x = width + 2;
			if (star.x > width + 2) star.x = -2;
			if (star.y > height + 2) star.y = -2;
		}
	};

	const resize = () => {
		const cssWidth = canvas.clientWidth || window.innerWidth;
		const cssHeight = canvas.clientHeight || window.innerHeight;
		const scale = Math.min(1, Math.sqrt(MAX_PIXELS / (cssWidth * cssHeight)));

		width = Math.max(1, Math.round(cssWidth * scale));
		height = Math.max(1, Math.round(cssHeight * scale));

		canvas.width = width;
		canvas.height = height;

		buildStars();
		draw(0);
	};

	// Reallocating the backing store and rebuilding the stars on every resize
	// event makes dragging the window feel choppy.
	let resizeTimer: ReturnType<typeof setTimeout> | undefined;
	const scheduleResize = () => {
		if (resizeTimer !== undefined) clearTimeout(resizeTimer);

		resizeTimer = setTimeout(() => {
			resizeTimer = undefined;
			resize();
		}, 120);
	};

	const tick = (time: number) => {
		if (!running) return;

		if (lastTime === 0) lastTime = time;

		const elapsed = time - lastTime;

		if (elapsed >= 1000 / TARGET_FPS) {
			draw(elapsed / (1000 / 60));
			lastTime = time;
		}

		frame = requestAnimationFrame(tick);
	};

	const start = () => {
		if (running) return;

		running = true;
		lastTime = 0;
		frame = requestAnimationFrame(tick);
	};

	const stop = () => {
		running = false;
		cancelAnimationFrame(frame);
	};

	const syncMotion = () => {
		if (motion.matches || document.hidden) {
			stop();
			draw(0);
			return;
		}

		start();
	};

	const onVisibility = () => {
		if (document.hidden) {
			stop();
			return;
		}

		syncMotion();
	};

	const onAccentChange = (rgb: Rgb) => {
		targetAccent = [...rgb];

		if (motion.matches) {
			draw(0);
		}
	};

	accentListeners.add(onAccentChange);
	resize();
	window.addEventListener('resize', scheduleResize);
	window.addEventListener('visibilitychange', onVisibility);
	motion.addEventListener('change', syncMotion);
	syncMotion();

	return {
		destroy: () => {
			stop();
			clearTimeout(resizeTimer);
			accentListeners.delete(onAccentChange);
			window.removeEventListener('resize', scheduleResize);
			window.removeEventListener('visibilitychange', onVisibility);
			motion.removeEventListener('change', syncMotion);
		}
	};
}
