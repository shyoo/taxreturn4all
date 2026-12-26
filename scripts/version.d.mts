export const BASE_VERSION: string;
export function isSemver(value: unknown): value is string;
export function stripBuildMetadata(version: string): string;
export function stripPrerelease(version: string): string;
export function toWixVersion(version: string): string;
export function versionFromDescribe(description: string): string | null;
export function resolveVersion(options?: {
	cwd?: string;
	env?: Record<string, string | undefined>;
}): string;
