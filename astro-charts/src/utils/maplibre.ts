// MapLibre GL, imported only with `import('./maplibre')` when a map opens, so
// its code (about 1.6 MB with the worker), stylesheet and worker stay out of
// the main bundle and are served from this site, not from a CDN.
import 'maplibre-gl/dist/maplibre-gl.css';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';
import { setWorkerUrl } from 'maplibre-gl';

// MapLibre finds its worker next to its own file, which a bundler moves.
setWorkerUrl(workerUrl);

export { Map, Marker, NavigationControl, Popup } from 'maplibre-gl';
