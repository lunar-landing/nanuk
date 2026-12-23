const origin = 'https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/'
const mirror = 'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/'

export function assetUrl(item, file) {
  return origin + 'pets/' + encodeURIComponent(item.id) + '/' + file + '?v=' + encodeURIComponent(item.version)
}

export function previewFallback(event) {
  const img = event.currentTarget
  if (!img.src.startsWith(origin)) return false
  img.src = img.src.replace(origin, mirror)
  return true
}

export async function loadManifest(item) {
  const url = assetUrl(item, 'pet.json')
  for (const src of [url, url.replace(origin, mirror)]) {
    try {
      const response = await fetch(src, { signal: AbortSignal.timeout(8000) })
      if (!response.ok) continue
      const pack = await response.json()
      if (pack.id === item.id && pack.version === item.version && pack.animations && Array.isArray(pack.extras ?? [])) {
        return pack
      }
    } catch { /* Try the other host if the first is unreachable. */ }
  }
  throw new Error('No matching pet manifest')
}
