// Ce que la page dit de la musique. Une journée sans données ne se confond jamais avec une journée
// sans écoute : le texte dépend de ce que l'on sait de la source.

import type { MetricHealth, SourceHealth, SourcesHealth } from './api'
import { addDays, parisDate } from './time'

const LISTEN_METRIC = 'music.listen'
// La source en direct ; un remplacement de token crée une nouvelle source : `listenbrainz-2`. Toute
// autre source (Last.fm jusqu'au 1er déc. 2026, l'export Apple) n'est plus qu'un historique.
const LIVE = /^listenbrainz\b/
const isListenbrainz = (source: SourceHealth) => LIVE.test(source.name)

export function formatMinutes(minutes: number | null): string {
  if (minutes === null) return '–'
  if (minutes < 60) return `${minutes} min`
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`
}

export function plural(count: number, word: string): string {
  return `${count} ${word}${count > 1 ? 's' : ''}`
}

const listenMetric = (health: SourcesHealth): MetricHealth | undefined =>
  health.metrics.find((metric) => metric.metric === LISTEN_METRIC)

export interface Alert {
  title: string
  text: string
}

/** La panne d'abord : si le connecteur se tait, l'absence de nouvelles écoutes n'apprend rien de plus. */
export function musicAlert(health: SourcesHealth | null): Alert | null {
  if (!health) return null
  const silent = health.sources.find((source) => isListenbrainz(source) && source.silent)
  if (silent) {
    const hours = Math.round(silent.silence_threshold_seconds / 3600)
    return {
      title: 'ListenBrainz ne répond plus.',
      text: `Aucun contact réussi depuis plus de ${hours} h : des écoutes peuvent manquer.`,
    }
  }
  const metric = listenMetric(health)
  if (metric?.stale) {
    const days = Math.round(metric.freshness_threshold_seconds / 86_400)
    return {
      title: 'Musique à vérifier.',
      text: `Aucune nouvelle écoute depuis ${days} jours : pause musicale, ou scrobbler arrêté ?`,
    }
  }
  return null
}

/** Le texte d'une journée sans écoute reçue. */
export function musicEmptyText(date: string, today: string, health: SourcesHealth | null): string {
  if (!health) return 'Aucune écoute reçue pour ce jour.'
  const coverage = listenMetric(health)?.coverage ?? []
  const day = (at: string) => parisDate(Date.parse(at))
  // Un historique (Last.fm, l'export Apple) couvre sa période, quoi que devienne ListenBrainz ensuite.
  const inHistory = coverage.some(
    (c) => !LIVE.test(c.source) && day(c.first_at) <= date && date <= day(c.last_at),
  )
  if (inHistory) return date === addDays(today, -1) ? 'Aucune écoute hier.' : 'Aucune écoute ce jour-là.'
  const sources = health.sources.filter(isListenbrainz)
  if (sources.length === 0) return "ListenBrainz n'est pas encore relié."
  if (sources.some((source) => source.silent)) {
    return 'Pas de données : ListenBrainz ne répond plus, cette journée peut être incomplète.'
  }
  // Avant ListenBrainz et hors de tout historique, on ne sait pas : le trou entre deux sources n'est pas un silence.
  const first = coverage.find((c) => LIVE.test(c.source))?.first_at
  if (!first || date < day(first)) {
    if (date !== today) return 'Pas de données musicales à cette date.'
  }
  if (date === today) return "Aucune écoute aujourd'hui."
  if (date === addDays(today, -1)) return 'Aucune écoute hier.'
  return 'Aucune écoute ce jour-là.'
}

/** L'onglet de la carte : il trie les découvertes comme les écoutes. */
export type MusicTab = 'tracks' | 'artists' | 'albums'

const TAB_LEVEL = { tracks: 'track', artists: 'artist', albums: 'album' } as const

/** Les découvertes d'un onglet, dans l'ordre du serveur. */
export function discoveriesOf<T extends { level: 'artist' | 'album' | 'track' }>(rows: T[], tab: MusicTab): T[] {
  return rows.filter((row) => row.level === TAB_LEVEL[tab])
}

/** Une liste longue montre ses premières lignes, puis « Tout afficher ». */
export const LIST_LIMIT = 10

/** Les lignes visibles, et combien restent cachées. */
export function visibleRows<T>(rows: T[], expanded: boolean, limit = LIST_LIMIT): { shown: T[]; hidden: number } {
  if (expanded || rows.length <= limit) return { shown: rows, hidden: 0 }
  return { shown: rows.slice(0, limit), hidden: rows.length - limit }
}

const NO_DISCOVERY: Record<MusicTab, string> = {
  tracks: 'Aucun titre découvert ce jour-là.',
  artists: 'Aucun artiste découvert ce jour-là.',
  albums: 'Aucun album découvert ce jour-là.',
}

export const noDiscoveryText = (tab: MusicTab) => NO_DISCOVERY[tab]
