const dateAndZone = /^(\d{4}-\d{2}-\d{2})\s+UTC([+-])(\d{1,2})(?::?(\d{2}))?$/;

/**
 * Converts a human date and zone such as `2026-12-09 UTC-4` into an ISO 8601
 * timestamp with the same calendar date and offset. Values that already look
 * like ISO 8601 are returned unchanged.
 */
export function isoDateTime(value: string): string {
	const match = dateAndZone.exec(value);

	if (!match) return value;

	const [, date, sign, hours, minutes = '00'] = match;

	if (!date || !sign || !hours) return value;

	return `${date}T00:00:00${sign}${hours.padStart(2, '0')}:${minutes}`;
}
