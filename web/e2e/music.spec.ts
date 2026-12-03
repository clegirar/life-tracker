import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
import { addDays, apiSession, checkLayout, DESKTOP, fullShot, listen, LISTENBRAINZ_TOKEN, login, noon, parisToday, previousDay, scrobble, send, waitForListens, type Listen } from './helpers'

// Les écoutes entrent par la vraie API d'ingestion, avec le token de la source, comme le collecteur.
// Noms fictifs. Chaque test a sa journée : le journal n'efface rien. Les écoutes Last.fm sont de
// l'historique ; la source en direct est ListenBrainz.
const today = parisToday()
const SHOTS = process.env.E2E_SCREENSHOTS ?? 'e2e-artifacts/screenshots'
const music = (page: Page) => page.getByTestId('music')
const info = (artist: string, track: string, ms: string) => ({
  key: `info-${artist}-${track}`,
  kind: 'lastfm.track_info',
  schema_version: 1,
  occurred_at: noon(addDays(today, -40)),
  payload: { artist, track, info: { track: { name: track, duration: ms } } },
})

const DAY: Listen[] = [
  { artist: 'Artiste Fictif', track: 'Titre fictif', album: 'Album fictif' },
  { artist: 'Artiste Fictif', track: 'Titre fictif - Remastered 2011', album: 'Album fictif' },
  { artist: 'ARTISTE FICTIF feat. Invité', track: 'Autre titre (Live)', album: 'Album fictif' },
  { artist: 'Second Groupe', track: 'Sans durée connue', album: 'Autre album' },
  { artist: 'Troisième', track: 'Sans album' },
]

async function seedDay(request: APIRequestContext, cookie: string, date: string) {
  await send(request, [
    ...DAY.map((listen, minute) => scrobble(date, minute, listen)),
    info('Artiste Fictif', 'Titre fictif', '180000'),
    info('Artiste Fictif', 'Autre titre', '300000'),
    info('Second Groupe', 'Sans durée connue', '0'),
  ])
  await waitForListens(request, cookie, date, DAY.length)
}

test('la section musique montre le nombre, le temps, l\'artiste du jour et les trois listes', async ({ page, request }) => {
  const date = addDays(today, -2)
  const cookie = await apiSession(request)
  await seedDay(request, cookie, date)

  await login(page)
  await previousDay(page, 2)
  await expect(page.getByTestId('listens')).toHaveText('5')
  // 180 × 2 + 300 = 660 s ; deux écoutes sont sans durée connue.
  await expect(page.getByTestId('minutes')).toHaveText('11 min')
  await expect(music(page).getByText('Sans compter 2 écoutes de durée inconnue.')).toBeVisible()
  // L'invité est un artiste à part : l'artiste du jour garde ses 3 écoutes, sous le dernier nom vu.
  await expect(music(page).getByText('ARTISTE FICTIF · 3 écoutes')).toBeVisible()

  const rows = music(page).locator('.row')
  // Deux versions d'un titre comptent pour un seul.
  await expect(rows).toHaveCount(4)
  await expect(rows.first()).toContainText('Titre fictif - Remastered 2011')
  await expect(rows.first().locator('.row-count')).toHaveText('2')

  await music(page).getByRole('button', { name: 'Artistes' }).click()
  await expect(music(page).getByRole('button', { name: 'Artistes' })).toHaveAttribute('aria-pressed', 'true')
  await expect(rows).toHaveCount(4)
  await expect(rows.first()).toContainText('2 titres')
  await expect(rows.filter({ hasText: 'Invité' }).locator('.row-count')).toHaveText('1')
  await expect(rows.first().locator('.row-count')).toHaveText('3')

  await music(page).getByRole('button', { name: 'Albums' }).click()
  await expect(rows).toHaveCount(2)
  await expect(rows.first()).toContainText('Album fictif')
  await expect(rows.getByText('Sans album')).toHaveCount(0)
})

test('une liste longue montre dix lignes, puis « Tout afficher » la déplie', async ({ page, request }) => {
  const date = addDays(today, -25)
  const cookie = await apiSession(request)
  // Douze titres jamais entendus : douze découvertes et douze lignes d'écoutes.
  await send(request, Array.from({ length: 12 }, (_, i) => scrobble(date, i, { artist: 'Groupe Bavard', track: `Titre bavard ${i + 1}`, album: 'Album Bavard' })))
  await waitForListens(request, cookie, date, 12)

  await login(page)
  await page.goto(`/jour/${date}`)
  const finds = page.getByTestId('discoveries')
  const list = page.getByTestId('listens-list')
  await expect(page.getByTestId('listens')).toHaveText('12')
  await expect(finds.locator('.find')).toHaveCount(10)
  await expect(finds.getByTestId('discoveries-count')).toHaveText('12')
  await expect(list.locator('.row')).toHaveCount(10)

  await list.getByRole('button', { name: 'Tout afficher (12)' }).click()
  await expect(list.locator('.row')).toHaveCount(12)
  await expect(list.getByRole('button', { name: 'Réduire' })).toHaveAttribute('aria-expanded', 'true')
  // Chaque section se déplie seule.
  await expect(finds.locator('.find')).toHaveCount(10)
  await finds.getByRole('button', { name: 'Tout afficher (12)' }).click()
  await expect(finds.locator('.find')).toHaveCount(12)
  await checkLayout(page)

  // Changer d'onglet replie ; une liste courte n'a pas de bouton.
  await music(page).getByRole('button', { name: 'Artistes' }).click()
  await expect(list.locator('.row')).toHaveCount(1)
  await expect(music(page).getByRole('button', { name: /Tout afficher|Réduire/ })).toHaveCount(0)
  await music(page).getByRole('button', { name: 'Titres' }).click()
  await expect(list.locator('.row')).toHaveCount(10)
  await expect(finds.locator('.find')).toHaveCount(10)

  await list.getByRole('button', { name: 'Tout afficher (12)' }).click()
  await list.getByRole('button', { name: 'Réduire' }).click()
  await expect(list.locator('.row')).toHaveCount(10)
})

test('une écoute à trois artistes compte une écoute, un titre et trois artistes', async ({ page, request }) => {
  const date = addDays(today, -19)
  const cookie = await apiSession(request)
  await send(request, [
    scrobble(date, 0, { artist: 'Alpha Fictif, Bêta Fictif & Gamma Fictif', track: 'Titre à trois', album: 'Album à trois' }),
  ])
  await waitForListens(request, cookie, date, 1)

  await login(page)
  await previousDay(page, 19)
  await expect(page.getByTestId('listens')).toHaveText('1')
  const rows = music(page).locator('.row')
  await expect(rows).toHaveCount(1)
  await expect(rows.first()).toContainText('Alpha Fictif, Bêta Fictif & Gamma Fictif')

  await music(page).getByRole('button', { name: 'Artistes' }).click()
  await expect(rows).toHaveCount(3)
  for (const name of ['Alpha Fictif', 'Bêta Fictif', 'Gamma Fictif']) {
    await expect(rows.filter({ hasText: name }).locator('.row-count')).toHaveText('1')
  }

  await music(page).getByRole('button', { name: 'Albums' }).click()
  await expect(rows).toHaveCount(1)
  await expect(rows.first()).toContainText('Alpha Fictif')
  await expect(rows.first()).not.toContainText('Gamma Fictif')
})

test('la journée de Paris : une écoute à 00:30 est du jour, pas de la veille', async ({ page, request }) => {
  const date = addDays(today, -3)
  const cookie = await apiSession(request)
  // 23:30 UTC la veille en hiver : 00:30 à Paris.
  await send(request, [
    {
      ...scrobble(date, 0, { artist: 'Nuit Fictive', track: 'Minuit passé' }),
      occurred_at: `${date}T00:30:00+01:00`,
    },
  ])
  await waitForListens(request, cookie, date, 1)
  await login(page)
  await previousDay(page, 3)
  await expect(music(page).locator('.row').getByText('Minuit passé')).toBeVisible()
  await previousDay(page, 1)
  await expect(music(page).getByText('Minuit passé')).toHaveCount(0)
})

/** ListenBrainz a commencé avant hier : une journée sans écoute depuis est une vraie journée sans écoute. */
async function seedListenbrainz(request: APIRequestContext, cookie: string) {
  const date = addDays(today, -22)
  await send(request, [listen(date, 0, { artist: 'Groupe Direct', track: 'Titre direct', album: 'Album direct' })], LISTENBRAINZ_TOKEN)
  await waitForListens(request, cookie, date, 1)
}

/** ListenBrainz se tait : `/v1/sources/health` le dit, sans attendre six heures. */
async function silenceListenbrainz(page: Page) {
  await page.route('**/v1/sources/health', async (route) => {
    const response = await route.fetch()
    const health = await response.json()
    health.sources.find((source: { name: string }) => source.name === 'listenbrainz').silent = true
    await route.fulfill({ response, json: health })
  })
}

test('une écoute ListenBrainz avec sa durée donne ses minutes', async ({ page, request }) => {
  const date = addDays(today, -23)
  const cookie = await apiSession(request)
  await send(
    request,
    [
      listen(date, 0, { artist: 'Groupe Écouté', track: 'Quatre minutes', album: 'Album Écouté', durationMs: 240_000 }),
      listen(date, 5, { artist: 'Groupe Écouté', track: 'Deux minutes', album: 'Album Écouté', durationMs: 120_000 }),
    ],
    LISTENBRAINZ_TOKEN,
  )
  await waitForListens(request, cookie, date, 2)

  await login(page)
  await page.goto(`/jour/${date}`)
  await expect(page.getByTestId('listens')).toHaveText('2')
  await expect(page.getByTestId('minutes')).toHaveText('6 min')
  await expect(music(page).getByText(/durée inconnue/)).toHaveCount(0)
  await expect(music(page).getByText('Groupe Écouté · 2 écoutes')).toBeVisible()
  await expect(music(page).locator('.row')).toHaveCount(2)
})

test('une journée sans écoute et une panne ne se confondent pas', async ({ page, request }) => {
  const cookie = await apiSession(request)
  await seedDay(request, cookie, addDays(today, -2))
  await seedListenbrainz(request, cookie)
  await login(page)
  await previousDay(page, 1)
  await expect(music(page).getByText('Aucune écoute hier.')).toBeVisible()
  await expect(page.getByTestId('listens')).toHaveCount(0)

  // Le connecteur se tait : la même journée n'est plus une journée sans écoute.
  await silenceListenbrainz(page)
  // L'adresse garde le jour.
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Hier' })).toBeVisible()
  await expect(page.getByTestId('music-alert')).toContainText('ListenBrainz ne répond plus.')
  await expect(music(page)).toContainText('Pas de données : ListenBrainz ne répond plus, cette journée peut être incomplète.')
  await expect(music(page).getByText('Aucune écoute hier.')).toHaveCount(0)
})

test('une panne de lecture ne ressemble pas à zéro écoute', async ({ page }) => {
  await page.route('**/v1/days/*/music', (route) => route.fulfill({ status: 500, body: '{}' }))
  await login(page)
  await expect(music(page).getByText("Impossible d'actualiser la musique.")).toBeVisible()
  await expect(music(page).getByText(/Aucune écoute/)).toHaveCount(0)
  await page.unroute('**/v1/days/*/music')
  await music(page).getByRole('button', { name: 'Réessayer' }).click()
  await expect(music(page).getByText("Impossible d'actualiser la musique.")).toHaveCount(0)
})

for (const [colorScheme, daysAgo] of [['light', 4], ['dark', 5]] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme })

    test(`musique à 390 px, ${colorScheme}`, async ({ page, request }) => {
      const date = addDays(today, -daysAgo)
      const cookie = await apiSession(request)
      await seedDay(request, cookie, date)
      const long = 'Un Nom Fictif Extrêmement Long Qui Ne Tient Pas Sur Une Seule Ligne De Téléphone'
      await send(request, [scrobble(date, 30, { artist: `${long}Sansespacedutoutpourvoirsilepagedéborde`, track: long, album: long })])
      await waitForListens(request, cookie, date, DAY.length + 1)
      const shot = (name: string) => page.screenshot({ path: `${SHOTS}/${colorScheme}-musique-${name}.png`, fullPage: true })

      await login(page)
      await previousDay(page, daysAgo)
      await expect(page.getByTestId('listens')).toHaveText(String(DAY.length + 1))
      expect(page.viewportSize()!.width).toBe(390)
      await checkLayout(page)
      await shot('1-titres')
      await music(page).getByRole('button', { name: 'Artistes' }).click()
      await checkLayout(page)
      await shot('2-artistes')
      await music(page).getByRole('button', { name: 'Albums' }).click()
      await checkLayout(page)
      await shot('3-albums')

      // Sur Mac : la barre latérale à gauche, la carte à côté du café.
      await page.setViewportSize({ width: 1280, height: 800 })
      await music(page).getByRole('button', { name: 'Titres' }).click()
      await checkLayout(page)
      await fullShot(page, `${SHOTS}/${colorScheme}-large-musique.png`)
      await page.setViewportSize({ width: 390, height: 844 })

      await page.route('**/v1/sources/health', async (route) => {
        const response = await route.fetch()
        const health = await response.json()
        health.metrics[0].stale = true
        await route.fulfill({ response, json: health })
      })
      await page.reload()
      await expect(page.getByTestId('music-alert')).toContainText('Musique à vérifier.')
      await checkLayout(page)
      await shot('4-a-verifier')

      // ListenBrainz se tait : l'alerte le nomme, et hier n'est plus une journée sans écoute.
      await page.unroute('**/v1/sources/health')
      await seedListenbrainz(request, cookie)
      await silenceListenbrainz(page)
      await page.goto(`/jour/${addDays(today, -1)}`)
      await expect(page.getByTestId('music-alert')).toContainText('ListenBrainz ne répond plus.')
      await expect(music(page)).toContainText('Pas de données : ListenBrainz ne répond plus')
      await checkLayout(page)
      await shot('5-listenbrainz-muet')
      await page.setViewportSize(DESKTOP)
      await checkLayout(page)
      await fullShot(page, `${SHOTS}/${colorScheme}-large-musique-listenbrainz-muet.png`)
    })
  })
}
