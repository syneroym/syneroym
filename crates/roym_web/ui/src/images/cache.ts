/// One session's pictures, by signed hash. A second tap on the same photo
/// makes no call.

const shown = new Map<string, string>();

export function cachedImage(hash: string): string | undefined {
  return shown.get(hash);
}

export function rememberImage(hash: string, url: string): void {
  shown.set(hash, url);
}

/// For a test: forget every remembered picture.
export function clearImageCache(): void {
  shown.clear();
}
