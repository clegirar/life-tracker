import { describe, expect, it } from 'vitest'
import type { SourcesHealth } from './api'
import { discoveriesOf, formatMinutes, LIST_LIMIT, musicAlert, musicEmptyText, noDiscoveryText, plural, visibleRows } from './music'

function health(overrides: { silent?: boolean; stale?: boolean; first?: string | null; connected?: boolean } = {}): SourcesHealth {
  const { silent = false, stale = false, first = '2026-10-01T10:00:00Z', connected = true } = overrides
  return {
    sources: connected
      ? [{ name: 'listenbrainz', last_seen_at: null, silence_threshold_seconds: 21_600, silent }]
      : [],
    metrics: [
      {
        metric: 'music.listen',
        first_event_at: first,
        last_event_at: first,
        freshness_threshold_seconds: 259_200,
        stale,
        coverage: first && connected ? [{ source: 'listenbrainz', first_at: first, last_at: first }] : [],
      },
    ],
    errors: 0,
  }
}

describe('formatMinutes', () => {
  it('ne confond pas zéro et inconnu', () => {
    expect(formatMinutes(null)).toBe('–')
    expect(formatMinutes(0)).toBe('0 min')
  })
  it('passe aux heures', () => {
    expect(formatMinutes(44)).toBe('44 min')
    expect(formatMinutes(60)).toBe('1 h 00')
    expect(formatMinutes(125)).toBe('2 h 05')
  })
})

it('accorde', () => {
  expect(plural(1, 'écoute')).toBe('1 écoute')
  expect(plural(3, 'écoute')).toBe('3 écoutes')
})

describe('musicAlert', () => {
  it('se tait quand tout va bien ou quand on ne sait pas', () => {
    expect(musicAlert(null)).toBeNull()
    expect(musicAlert(health())).toBeNull()
  })
  it('signale un connecteur muet, avec son seuil', () => {
    expect(musicAlert(health({ silent: true }))?.text).toContain('plus de 6 h')
  })
  it('alerte douce après 3 jours sans écoute', () => {
    expect(musicAlert(health({ stale: true }))?.title).toBe('Musique à vérifier.')
    expect(musicAlert(health({ stale: true }))?.text).toContain('3 jours')
  })
  it('la panne passe avant', () => {
    expect(musicAlert(health({ silent: true, stale: true }))?.title).toBe('ListenBrainz ne répond plus.')
  })
  it('suit une source remplacée, mais pas un homonyme', () => {
    const renamed = health({ silent: true })
    renamed.sources[0].name = 'listenbrainz-2'
    expect(musicAlert(renamed)).not.toBeNull()
    renamed.sources[0].name = 'listenbrainzish'
    expect(musicAlert(renamed)).toBeNull()
  })
})

describe('musicEmptyText', () => {
  const today = '2026-10-31'
  it('une vraie journée sans écoute', () => {
    expect(musicEmptyText(today, today, health())).toBe("Aucune écoute aujourd'hui.")
    expect(musicEmptyText('2026-10-30', today, health())).toBe('Aucune écoute hier.')
    expect(musicEmptyText('2026-10-20', today, health())).toBe('Aucune écoute ce jour-là.')
  })
  it('ne prétend jamais à une journée vide quand les données manquent', () => {
    for (const text of [
      musicEmptyText(today, today, null),
      musicEmptyText(today, today, health({ connected: false })),
      musicEmptyText(today, today, health({ silent: true })),
      musicEmptyText('2026-09-01', today, health()),
      musicEmptyText('2026-10-20', today, health({ first: null })),
    ]) {
      expect(text).not.toMatch(/^Aucune écoute (aujourd|hier|ce jour)/)
    }
  })
  it("compare en jours de Paris : 23 h 30 UTC appartient déjà au lendemain", () => {
    const first = health({ first: '2026-10-09T23:30:00Z' })
    expect(musicEmptyText('2026-10-10', today, first)).toBe('Aucune écoute ce jour-là.')
    expect(musicEmptyText('2026-10-09', today, first)).toBe('Pas de données musicales à cette date.')
  })
})

describe('un historique importé', () => {
  const withHistory = (silent = false): SourcesHealth => {
    const base = health({ silent, first: '2026-10-20T10:00:00Z' })
    base.metrics[0].first_event_at = '2022-01-26T10:00:00Z'
    base.metrics[0].coverage = [
      { source: 'apple', first_at: '2022-01-26T10:00:00Z', last_at: '2026-10-15T10:00:00Z' },
      { source: 'listenbrainz', first_at: '2026-10-20T10:00:00Z', last_at: '2026-10-30T10:00:00Z' },
    ]
    return base
  }
  const today = '2026-11-01'

  it("dit qu'un jour de sa période n'a pas d'écoute, même si ListenBrainz se tait aujourd'hui", () => {
    expect(musicEmptyText('2023-05-01', today, withHistory())).toBe('Aucune écoute ce jour-là.')
    expect(musicEmptyText('2023-05-01', today, withHistory(true))).toBe('Aucune écoute ce jour-là.')
  })
  it("ne confond pas le trou entre l'export et ListenBrainz avec un silence", () => {
    expect(musicEmptyText('2026-10-17', today, withHistory())).toBe('Pas de données musicales à cette date.')
  })
  it('ne sait rien avant le début de son historique', () => {
    expect(musicEmptyText('2021-05-01', today, withHistory())).toBe('Pas de données musicales à cette date.')
  })
  it('laisse ListenBrainz répondre après son démarrage', () => {
    expect(musicEmptyText('2026-10-25', today, withHistory())).toBe('Aucune écoute ce jour-là.')
  })
})

describe('le passage de Last.fm à ListenBrainz', () => {
  // Last.fm jusqu'au 1er déc., rien du 1er au 3, ListenBrainz depuis le 3.
  const switched = (silent = false): SourcesHealth => {
    const base = health({ silent, first: '2026-12-03T09:00:00Z' })
    base.metrics[0].first_event_at = '2026-10-01T10:00:00Z'
    base.metrics[0].coverage = [
      { source: 'lastfm', first_at: '2026-10-01T10:00:00Z', last_at: '2026-12-01T11:14:00Z' },
      { source: 'listenbrainz', first_at: '2026-12-03T09:00:00Z', last_at: '2026-12-03T09:00:00Z' },
    ]
    return base
  }
  const today = '2026-12-05'

  it('un jour couvert par Last.fm compte comme historique', () => {
    expect(musicEmptyText('2026-11-20', today, switched())).toBe('Aucune écoute ce jour-là.')
    expect(musicEmptyText('2026-11-20', today, switched(true))).toBe('Aucune écoute ce jour-là.')
  })
  it('le trou entre Last.fm et ListenBrainz reste sans données', () => {
    expect(musicEmptyText('2026-12-02', today, switched())).toBe('Pas de données musicales à cette date.')
  })
  it('ListenBrainz muet : alerte et texte le nomment', () => {
    expect(musicAlert(switched(true))?.title).toBe('ListenBrainz ne répond plus.')
    expect(musicEmptyText('2026-12-04', today, switched(true))).toBe(
      'Pas de données : ListenBrainz ne répond plus, cette journée peut être incomplète.',
    )
  })
  it('sans source ListenBrainz, la dit pas encore reliée', () => {
    expect(musicEmptyText(today, today, health({ connected: false }))).toBe("ListenBrainz n'est pas encore relié.")
  })
  it('une source Last.fm ne fait pas la source en direct', () => {
    const old = health()
    old.sources[0].name = 'lastfm'
    old.sources[0].silent = true
    expect(musicAlert(old)).toBeNull()
  })
})

describe('les listes de la carte', () => {
  const rows = (levels: ('artist' | 'album' | 'track')[]) => levels.map((level, i) => ({ level, i }))

  it("un onglet garde ses seules découvertes, dans l'ordre du serveur", () => {
    const all = rows(['artist', 'album', 'track', 'artist', 'track'])
    expect(discoveriesOf(all, 'tracks').map((r) => r.i)).toEqual([2, 4])
    expect(discoveriesOf(all, 'artists').map((r) => r.i)).toEqual([0, 3])
    expect(discoveriesOf(all, 'albums').map((r) => r.i)).toEqual([1])
    expect(discoveriesOf([], 'albums')).toEqual([])
  })

  it('une liste longue montre dix lignes, puis tout une fois dépliée', () => {
    const many = Array.from({ length: 23 }, (_, i) => i)
    expect(visibleRows(many, false)).toEqual({ shown: many.slice(0, LIST_LIMIT), hidden: 13 })
    expect(visibleRows(many, true)).toEqual({ shown: many, hidden: 0 })
    expect(visibleRows(many.slice(0, 10), false)).toEqual({ shown: many.slice(0, 10), hidden: 0 })
    expect(visibleRows(many.slice(0, 11), false).hidden).toBe(1)
  })

  it('le texte vide nomme le niveau', () => {
    expect(noDiscoveryText('tracks')).toBe('Aucun titre découvert ce jour-là.')
    expect(noDiscoveryText('artists')).toBe('Aucun artiste découvert ce jour-là.')
    expect(noDiscoveryText('albums')).toBe('Aucun album découvert ce jour-là.')
  })
})
