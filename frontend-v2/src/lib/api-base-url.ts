interface BrowserLocation {
  origin: string;
  hostname: string;
  protocol: string;
}

const LOOPBACK_HOSTS = ["localhost", "127.0.0.1", "[::1]", "::1"];

export function isWindowsLoopbackPortal(hostname: string, userAgent: string): boolean {
  return (hostname === "localhost" || hostname === "127.0.0.1") && /\bWindows NT\b/i.test(userAgent);
}

export function getBrowserApiBaseURL(configuredUrl: string | undefined, location: BrowserLocation): string {
  const baseUrl = configuredUrl?.trim();
  if (!baseUrl || baseUrl === "/api") return "/api";
  try {
    const endpoint = new URL(baseUrl, location.origin);
    if (!["http:", "https:"].includes(endpoint.protocol)
      || (location.protocol === "https:" && endpoint.protocol === "http:")
      || (LOOPBACK_HOSTS.includes(endpoint.hostname) && !LOOPBACK_HOSTS.includes(location.hostname))) return "/api";
    return baseUrl;
  } catch {
    return "/api";
  }
}
