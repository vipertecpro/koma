# A real catalogue from open data

Koma started with an invented catalogue: made-up series with drawn covers, so the repository
carried no one else's work. Fans want the shows they actually watch, though, and their characters.
This chapter covers how Koma builds a real catalogue of 3,000 anime and their casts from sources
whose licences allow it, and what it does not take.

```bash
cargo run --release -- koma:catalogue          # fetches, caches, and writes storage/catalogue/catalogue.json
scripts/db.sh koma:seed                        # seeds from catalogue.json when it exists
scripts/db.sh koma:seed --invented             # the invented catalogue, as tests and CI use
```

The importer is in [`src/catalogue`](../src/catalogue), and the command is
[`src/console/catalogue.rs`](../src/console/catalogue.rs). Everything it fetches is cached under
`storage/catalogue/`, which git ignores, so a second run takes seconds and the data is never
committed.

## Choosing sources by their licence

| Source | What Koma takes | Licence |
|---|---|---|
| [manami-project/anime-offline-database](https://github.com/manami-project/anime-offline-database) | Titles, format, episodes, season, studios, tags, the cross-site score, poster URLs | ODbL 1.0 (database), DbCL 1.0 (contents) |
| [Wikidata](https://www.wikidata.org) | English and Japanese titles, how widely documented a show is, characters, their kinds, genders, groups and voice actors | CC0 |
| [Wikipedia](https://en.wikipedia.org) REST summaries | Synopses, character biographies, lead images | CC BY-SA 4.0 |

Sources Koma looked at and did not use:

- **AniList's API** has the richest data, but its terms forbid "Hoarding or mass collection of
  data" and using it to build "anime and manga list or tracker services". Koma is a tracker. The
  owner of a fork could ask AniList for permission (contact@anilist.co); until then it stays out.
- **Jikan** is an unofficial API that scrapes MyAnimeList, whose terms forbid scraping and
  aggregating its data.
- **Kitsu**'s terms forbid copying its content.
- **Streaming sites** that host episodes without a licence. Koma links to nothing like that.

The ODbL asks for attribution and share-alike on the database. Koma credits every source in the
footer of every page. Wikipedia text is shown unchanged next to a link to its article with the
licence named ("From Wikipedia, under CC BY-SA 4.0"), as the licence asks.

## Artwork is linked, never copied

Posters and character art belong to their studios and artists, and no open licence covers them.
manami's database carries poster URLs on MyAnimeList's CDN, and Wikipedia shows character art
under fair use. Koma stores only those URLs, never the images. The browser loads them from their
original host with `referrerPolicy="no-referrer"`. Every page credits where the art comes from, and
one environment variable turns all of it off:

```dotenv
KOMA_REMOTE_ART=false
```

With that set, [`src/support/artwork.rs`](../src/support/artwork.rs) leaves every image URL out of
the responses, and posters and portraits fall back to the drawn ones.

Character items on Wikidata often carry a Commons image, but for anime characters that image is
usually a **cosplay photo**: a real person, shown as if they were the character. Koma doesn't use
it. A character gets their Wikipedia article's lead image (their own art), or the typographic
portrait when there is none.

## Picking 3,000 series

manami's database has 41,537 entries, many of them music videos, specials and shows nobody has
written about. The importer keeps TV series, films, ONAs and OVAs that have a Wikidata item,
leaves out anything tagged hentai or erotica, and ranks the rest:

```
rank = Wikipedia language editions covering the show
     + 0.6 × editions covering the manga or franchise it adapts (capped at 80)
     + 1.5 × the cross-site score
```

Sitelinks alone underrated new hits: *Frieren* had few Wikipedia editions in its first year but its
manga had many, and the parent term brings it up. The cap stops a long-running franchise lifting
every one of its spin-offs.

## Characters in four small queries

The first version asked Wikidata for each show's characters in one SPARQL query, with two optional
hops to the source manga, and it timed out at 60 seconds. Characters are usually recorded on the
manga or the franchise, not the TV season, so the importer now asks in four cached steps:

1. **Works.** For each show, the works it is based on or part of, two hops at most (a TV season
   finds its manga), in batches of 150.
2. **Appearances.** Every character recorded as "present in work" (P1441) for those works, real
   people left out, in batches of 40.
3. **Casts**, computed locally: characters with an English Wikipedia article first, then by how
   many Wikipedias cover them, 16 per show.
4. **People.** Names, native names, gender, kind, group and voice actors, for the kept characters
   only, in batches of 80.

Each step saves its cache after every batch, so an interrupted import picks up where it stopped.
The query service allows about a minute of query time per minute per client. The importer pauses
a second between batches and backs off exponentially on a `429`, honouring `Retry-After`.

Requests identify themselves with a generic User-Agent naming the project, as Wikimedia asks.
Set `CATALOGUE_USER_AGENT` to add your own contact details.

## A colour from every poster

For each series, the importer downloads the poster's small thumbnail once and decodes it with the
`image` crate. It shrinks the thumbnail to 24×36, sorts the pixels into 18 hue buckets weighted by
how vivid they are, and takes the strongest bucket's hue. Saturation is clamped to 0.5–0.85 and
lightness set to 0.64, so every colour reads on the dark page. That is
[`colour.rs`](../src/catalogue/colour.rs), and the result is the series' `theme_colour`.
[Chapter 03](03-design-system.md#every-series-its-own-colour) shows how pages use it. A series
without a poster gets a stand-in colour from its id.

## What the seeder does with it

`koma:seed` loads `catalogue.json` when it exists. It copies series, characters and the
`character_series` links with `COPY`, numbers episodes ("Episode 1", …) with air dates estimated
weekly from the season start, and then builds fans, follows and watchlists around the real shows
as before. No open source carries episode titles, so episodes are numbered. Tests and CI have no
`catalogue.json` and seed the invented catalogue, so they never touch the network.

## Try it

- <https://koma.test/series> lists the catalogue by popularity. Open a series to see its colour,
  cast and story.
- Open a character from a cast. Characters with an English Wikipedia article have a biography;
  the rest show what Wikidata knows.
- Set `KOMA_REMOTE_ART=false` in `.env`, restart, and every poster and portrait becomes a drawn one.
