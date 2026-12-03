# 推し, birthdays and pilgrimage: what ties fans to a story

A watchlist records what a fan has seen. Fans of anime care about more than that: the one character
they hold dearest, that character's birthday, and the real streets and shrines a story was drawn
from. This chapter covers the layer of Koma built around those three Japanese fan customs, and the
phone features that carry them (reminders, a fan card with a QR code, a stamp book for real places,
and an app lock).

| Custom | What it is | In Koma |
|---|---|---|
| 推し (oshi) | "The one I push": the character a fan supports above all | One per fan, shown on their profile, fan card and home |
| 誕生日 (tanjōbi) | Official accounts post birthday art at midnight in Japan, and fans celebrate together | Birthdays on Japan time, a wish once a year, a count of every fan who wished |
| 聖地巡礼 (seichi junrei) | "Pilgrimage to sacred places": visiting the real places a story is set in | Places from Wikidata, a distance worked out on the phone, a stamp per place |

The stamp is a hanko (判子), the vermilion seal Japanese stations and shrines press into a
visitor's stamp book. The same seal marks a fan's 推し.

## The data, from Wikidata

Birthdays and places come from the same CC0 source as the characters (chapter 06), in the same
cached, batched queries:

- **Birthdays.** A character's date of birth (P569) when Wikidata knows it to the day (precision
  11), or their "birthday" (P3150), which links to an item named like "October 11". Koma keeps the
  month and day only: a fictional character's birth year rarely means anything, and the day is what
  fans celebrate. About one in seven of the best-known characters has one.
- **Places.** A work's narrative location (P840) when that place has coordinates (P625). Countries,
  prefectures, cities, continents and planets are left out (`FILTER NOT EXISTS` on eight broad
  types), so what remains is a station, a shrine, a school, a district: somewhere a fan can stand.
  About four in ten of the best-known works have at least one.

[`src/catalogue/sources.rs`](../src/catalogue/sources.rs) has both queries and the small parsers
(`point("Point(lon lat)")` reads longitude first, as WKT does; tests cover both).

The tables are in
[`database/migrations/2026_12_03_120000_add_oshi_birthdays_and_places.rs`](../database/migrations/2026_12_03_120000_add_oshi_birthdays_and_places.rs).
Constraints keep the data honest at the database: a birthday's month is 1 to 12, a place lies on
the Earth, a wish is unique per character, year and fan (its primary key), and so is a stamp.

## One 推し at a time, with exact counts

`users.oshi_id` points at the character, so "one at a time" is the schema, not a rule in code. Each
character keeps `oshi_count`, which the character page shows ("推し of 1,204 fans") and the
birthday rail sorts by. Choosing a new 推し has to move one fan from one count to another without
ever losing or doubling them, even when the same fan taps twice:

```rust
// src/actions/oshi.rs
db::transaction(async |_| {
    let previous = db::query!("SELECT oshi_id FROM users WHERE id = {user_id} FOR UPDATE")...;
    if previous == Some(character_id) { return Ok(()); }
    // set users.oshi_id, +1 on the new character, -1 on the previous one
})
```

`FOR UPDATE` locks the fan's row, so a second request waits until the first has committed and
then sees the new 推し, and does nothing.

The two characters' rows are locked too, always in id order
(`SELECT id FROM characters WHERE id IN (...) ORDER BY id FOR NO KEY UPDATE`). Without the order,
fan A moving from Rin to Sakura while fan B moves from Sakura to Rin could each lock one character
and wait forever for the other, and Postgres would kill one of them as a deadlock. Follows use the
same rule for the two fans' counters ([`src/actions/follows.rs`](../src/actions/follows.rs)).
`NO KEY UPDATE` is the lighter lock: it still lets other rows reference the character by foreign key
while the count changes.

One trap worth knowing: `users.oshi_id` is a foreign key with `ON DELETE SET NULL`, so
`TRUNCATE characters CASCADE` would truncate **users** too (CASCADE follows every foreign key that
points at the table, whatever its ON DELETE says). The seeder clears the 推し, drops that one
constraint, reloads the catalogue and adds it back
([`database/seeders/catalogue.rs`](../database/seeders/catalogue.rs)).

## Birthdays on Japan time

Official birthday art goes up at midnight in Japan, so a fan in Mumbai or Lisbon sees "Today" at
the same moment as fans in Tokyo:

```rust
// src/actions/birthdays.rs
pub fn today() -> laravel::Result<Date> {
    Ok(laravel::now().in_tz("Asia/Tokyo")?.date())
}
```

A 29 February birthday is kept on the 28th in other years, as fans do. `days_until_birthday`
handles it in one place, and a plain unit test walks through common and leap years.

On the day, a fan can wish the character a happy birthday. The insert is
`ON CONFLICT DO NOTHING` on the `(character_id, year, user_id)` key, so wishing twice counts once,
and any other day answers 422. The count of wishes is the point: a fan sees they are celebrating
with everyone else.

That count is read on every visit to a popular character's page, so it is kept, not counted: when
the insert lands, the same transaction adds one to `birthday_wish_counts (character_id, year)`.
Reading it is one primary-key lookup however many fans wished, and because the counter only moves
when a wish was really inserted, a double tap can't inflate it.

## Pilgrimage without tracking

A stamp book needs to know a fan is at the place. Koma decided it should never learn where a fan
is, so the phone does the measuring:

1. The series screen lists its places with their coordinates (public data).
2. The fan taps "How far am I?". The phone asks its own GPS once (NativePHP's geolocation plugin)
   and works out each distance on the phone (haversine, in
   [`koma-mobile/resources/js/native.ts`](https://github.com/vipertecpro/koma-mobile/blob/main/resources/js/native.ts)).
3. Within a kilometre, a Stamp button appears. The request is `POST /api/v1/places/{id}/stamps`
   with no body. A feature test posts coordinates to the app and checks that none reach the API.

The server records the place and the day (`stamped_on`, a date), and nothing else. Even the time
would say more than a stamp book needs: when someone was standing at a shrine. A fan could claim a
stamp from home; that is the trade for not tracking anyone, and a stamp is a keepsake, not a
competition. A stamp taken by mistake comes back out with `DELETE /api/v1/places/{id}/stamps`
(the small × beside it in the app), and the place's count moves back in the same transaction.

## The fan card

`/@handle/card` shows a fan as a trading card (63 by 88, the size of a real one): their 推し large
in that series' colour, their numbers, and a QR code of their profile URL. The server draws the QR
code as SVG with the same small library that draws the two-step sign-in code, so nothing third
party is involved and the page needs no script to show it. A holographic sheen moves across the
card, and stands still when the fan has asked for reduced motion.

In the app, "Scan a fan card" opens the camera (NativePHP's scanner plugin). The app only follows a
code that is a profile URL on Koma's own address; anything else is "That code isn't a Koma fan
card." A QR code is an untrusted string, so it never becomes a link to somewhere else.

## Reminders without a push server

Push notifications need a server that knows every phone. The reminders Koma has today don't:
the phone sets them itself (NativePHP's local notifications plugin).

- **The 推し's birthday**: one yearly notification at 9 in the morning on the phone's clock,
  `LocalNotifications::schedule('oshi-birthday')->yearlyOn($month, $day, '09:00')`. Choosing a new
  推し moves it, letting go clears it, signing out clears it, and the home screen re-checks it so a
  推し chosen on the web is reminded too ([`koma-mobile/app/Services/Reminders.php`](https://github.com/vipertecpro/koma-mobile/blob/main/app/Services/Reminders.php)).
- **Episode days**: a background task, `koma:remind`, runs while the app is closed
  (`Schedule::command('koma:remind')->everySixHours()->onAnyNetwork()` in
  [`koma-mobile/routes/console.php`](https://github.com/vipertecpro/koma-mobile/blob/main/routes/console.php)). Android runs it about every six
  hours; iOS decides when, often overnight. It asks `GET /api/v1/me/upcoming` for the next episode
  of each airing series the fan follows and sets a one-off notification for any due within a day
  and a half, once per episode.

The catalogue dates aired episodes weekly from the season a series started in, so the next episode
is projected on the same weekly beat ([`src/actions/airing.rs`](../src/actions/airing.rs)). The
notification says the episode "should be out today", never that it is: the date is an estimate.

Firebase push arrives with milestone 3, for things only a server knows (a reply, a new follower).

## The app lock

Fans share phones and hand them round at screenings. With the lock on, Koma asks for Face ID, a
fingerprint or the phone's passcode every time the app is opened, and when it comes back after ten
minutes in the background
([`koma-mobile/app/Services/AppLock.php`](https://github.com/vipertecpro/koma-mobile/blob/main/app/Services/AppLock.php)).

Both are decided on the server side of the app, where the screen can't skip them:

- Opening the app is a full page load; every later screen is an Inertia visit with an `X-Inertia`
  header. So a GET without that header means "just opened", and the middleware locks
  ([`koma-mobile/app/Http/Middleware/RequireUnlock.php`](https://github.com/vipertecpro/koma-mobile/blob/main/app/Http/Middleware/RequireUnlock.php)).
- Coming back is a `visibilitychange` event; after ten minutes the page asks the server for the
  same screen again, and the lock answers first.
- Unlocking needs a one-time challenge that only showing the lock screen creates, so a request
  posted straight to `/unlock` does nothing. Turning it on asks for
the face or finger first, so nobody locks themselves out of an app their phone can't unlock. The
switch lives in the Keychain / Keystore next to the sign-in token.

It keeps a curious friend out, not a determined attacker. NativePHP's own docs say the same of
biometrics; what protects the account is the token, which never leaves secure storage.

## Tests

| Where | What it proves |
|---|---|
| [`tests/bonds.rs`](../tests/bonds.rs) | One 推し at a time with exact counts; guests are sent to sign in; birthdays on Japan time and wished once a year; the leap-day rule; the app's home has the 推し and today's birthdays; a stamp counts once, keeps only the day and comes back out; the fan card's QR code points at the profile; the next episode is projected a week on |
| [`src/actions/airing.rs`](../src/actions/airing.rs) | The weekly projection, a finished run, an unknown length |
| [`koma-mobile/tests/Feature/BondsTest.php`](https://github.com/vipertecpro/koma-mobile/blob/main/tests/Feature/BondsTest.php) | The app's 推し, wishes, stamps (no location sent) and taking one back, fan card, the lock on opening and after ten minutes, the unlock challenge, sign-out clearing, and the background task |
| [`koma-mobile/tests/Feature/RemindersTest.php`](https://github.com/vipertecpro/koma-mobile/blob/main/tests/Feature/RemindersTest.php) | An episode reminded once and only within 36 hours; the yearly birthday, the 28th for a leap day; nothing set off the phone |
