<?php

namespace Tests\Feature;

use App\Http\Middleware\HandleInertiaRequests;
use Illuminate\Console\Scheduling\Schedule;
use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Illuminate\Testing\TestResponse;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class BondsTest extends TestCase
{
    public function test_a_fan_makes_a_character_their_oshi_and_the_phone_keeps_the_birthday(): void
    {
        Http::fake([
            'api.koma.example/api/v1/characters/kaguya-shinomiya' => Http::response($this->character(isOshi: false)),
            'api.koma.example/api/v1/characters/kaguya-shinomiya/oshi' => Http::response([
                'character' => $this->card(),
                'bonds' => $this->bonds(isOshi: true),
            ]),
        ]);

        $this->signIn()
            ->get('/characters/kaguya-shinomiya')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('characters/Show')
                ->where('bonds.is_oshi', false)
                ->where('bonds.birthday.label', '1 January')
            );

        $this->from('/characters/kaguya-shinomiya')
            ->put('/characters/kaguya-shinomiya/oshi')
            ->assertRedirect('/characters/kaguya-shinomiya')
            ->assertSessionHas('status', 'Kaguya Shinomiya is your 推し now.');

        Http::assertSent(fn (Request $request) => $request->method() === 'PUT'
            && $request->url() === 'https://api.koma.example/api/v1/characters/kaguya-shinomiya/oshi');
        $this->assertSame('kaguya-shinomiya', $this->reminders->oshi[0]['character']['slug']);
        $this->assertSame(['month' => 1, 'day' => 1], array_intersect_key($this->reminders->oshi[0]['birthday'], ['month' => 0, 'day' => 0]));
    }

    public function test_letting_go_clears_the_birthday_reminder(): void
    {
        Http::fake([
            'api.koma.example/api/v1/characters/kaguya-shinomiya/oshi' => Http::response([
                'character' => $this->card(),
                'bonds' => $this->bonds(isOshi: false),
            ]),
        ]);

        $this->signIn()->delete('/characters/kaguya-shinomiya/oshi')->assertRedirect();

        Http::assertSent(fn (Request $request) => $request->method() === 'DELETE');
        $this->assertSame([['character' => null, 'birthday' => null]], $this->reminders->oshi);
    }

    public function test_a_birthday_wish_is_sent_and_any_other_day_is_turned_away(): void
    {
        Http::fake([
            'api.koma.example/api/v1/characters/kaguya-shinomiya/wishes' => Http::sequence()
                ->push(['character' => $this->card(), 'bonds' => $this->bonds(isOshi: false)])
                ->push(['message' => 'Invalid', 'errors' => ['character' => ["It isn't their birthday today."]]], 422),
        ]);

        $this->signIn()->post('/characters/kaguya-shinomiya/wishes')->assertRedirect()->assertSessionHasNoErrors();
        $this->post('/characters/kaguya-shinomiya/wishes')
            ->assertRedirect()
            ->assertSessionHasErrors(['character' => "It isn't their birthday today."]);
    }

    public function test_home_shows_the_oshi_and_todays_birthdays_and_keeps_the_reminder_in_step(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response(['app' => 'Koma', 'api' => 'v1', 'version' => '0.1.0', 'laravel_rust' => '0.1.4']),
            'api.koma.example/api/v1/me' => Http::response(['me' => $this->apiMe(), 'profile' => $this->apiProfile()]),
            'api.koma.example/api/v1/discover' => Http::response([
                'featured' => null,
                'continuing' => [],
                'popular' => [],
                'airing' => [],
                'top_rated' => [],
                'oshi' => [
                    'character' => $this->spotlight(),
                    'since' => 'December 2026',
                    'birthday' => ['label' => '1 January', 'month' => 1, 'day' => 1, 'today' => false, 'days_until' => 29],
                    'wished' => false,
                ],
                'born_today' => [$this->spotlight()],
            ]),
        ]);

        $this->signIn()
            ->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('discover.oshi.character.slug', 'kaguya-shinomiya')
                ->where('discover.oshi.birthday.days_until', 29)
                ->has('discover.born_today', 1)
            );

        $this->assertSame('kaguya-shinomiya', $this->reminders->oshi[0]['character']['slug']);
        $this->assertSame(1, $this->reminders->oshi[0]['birthday']['month']);
    }

    public function test_a_stamp_sends_the_place_and_never_where_the_fan_is(): void
    {
        Http::fake(['api.koma.example/api/v1/places/5/stamps' => Http::response(['stamped' => true, 'stamps_count' => 4])]);

        $this->signIn()
            ->from('/series/starlight-relay')
            ->post('/places/5/stamps', ['latitude' => 35.6, 'longitude' => 139.7])
            ->assertRedirect('/series/starlight-relay');

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/places/5/stamps'
            && $request->data() === []);
    }

    public function test_a_fan_takes_a_stamp_back_out(): void
    {
        Http::fake(['api.koma.example/api/v1/places/5/stamps' => Http::response(['stamped' => false, 'stamps_count' => 3])]);

        $this->signIn()
            ->from('/series/starlight-relay')
            ->delete('/places/5/stamps')
            ->assertRedirect('/series/starlight-relay')
            ->assertSessionHas('status', 'The stamp is out of your book.');

        Http::assertSent(fn (Request $request) => $request->method() === 'DELETE'
            && $request->url() === 'https://api.koma.example/api/v1/places/5/stamps');
    }

    public function test_the_fan_card_comes_from_the_api(): void
    {
        Http::fake([
            'api.koma.example/api/v1/me/card' => Http::response(['card' => [
                'profile' => ['name' => 'Mika Hoshino', 'handle' => 'mika', 'avatar_url' => null, 'joined' => 'March 2025'],
                'oshi' => $this->spotlight(),
                'number' => 'No. 000007',
                'url' => 'https://koma.test/@mika',
                'qr' => '<svg></svg>',
                'watching' => 3,
                'completed' => 12,
                'stamps' => 2,
            ]]),
        ]);

        $this->signIn()
            ->get('/me/card')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('FanCard')
                ->where('card.number', 'No. 000007')
                ->where('card.oshi.slug', 'kaguya-shinomiya')
            );
    }

    public function test_the_app_lock_asks_again_after_ten_minutes_away(): void
    {
        Http::fake([
            ...$this->noPosts(),
            'api.koma.example/api/v1/me' => Http::response(['me' => $this->apiMe(), 'profile' => $this->apiProfile()]),
        ]);

        $this->signIn()->from('/me')->put('/settings/lock', ['enabled' => true])->assertRedirect('/me');
        $this->visit('/me')->assertOk()->assertJsonPath('props.locked', true);

        $this->travel(11)->minutes();
        $this->visit('/me')->assertRedirect('/locked');
        // A stray POST can't unlock: only one that follows the lock screen.
        $this->post('/unlock')->assertRedirect('/locked');
        $this->get('/locked')->assertOk()->assertInertia(fn (Assert $page) => $page->component('Locked'));
        $this->post('/unlock')->assertRedirect('/me');
        $this->visit('/me')->assertOk();
        $this->post('/unlock')->assertRedirect('/locked');

        // Opening the app again is a full page load, and it always asks, however soon.
        $this->travel(1)->minutes();
        $this->get('/me')->assertRedirect('/locked');
        $this->get('/locked');
        $this->post('/unlock')->assertRedirect('/me');

        $this->put('/settings/lock', ['enabled' => false]);
        $this->travel(30)->minutes();
        $this->get('/me')->assertOk()->assertInertia(fn (Assert $page) => $page->where('locked', false));
    }

    /** A screen change inside the app: an Inertia visit, not a fresh page load. */
    private function visit(string $uri): TestResponse
    {
        $version = app(HandleInertiaRequests::class)->version(request());
        $response = $this->withHeaders(['X-Inertia' => 'true', 'X-Inertia-Version' => (string) $version])->get($uri);
        $this->flushHeaders();

        return $response;
    }

    public function test_signing_out_clears_the_lock_and_the_reminders(): void
    {
        Http::fake(['api.koma.example/api/v1/tokens/current' => Http::response(null, 204)]);

        $this->signIn()->put('/settings/lock', ['enabled' => true]);
        $this->post('/logout')->assertRedirect('/login');

        $this->assertNull(session('koma.app_lock'));
        $this->assertSame([['character' => null, 'birthday' => null]], $this->reminders->oshi);
    }

    public function test_the_background_task_sets_reminders_for_upcoming_episodes(): void
    {
        Http::fake([
            'api.koma.example/api/v1/me/upcoming' => Http::response(['upcoming' => [
                ['series' => ['slug' => 'starlight-relay', 'title' => 'Starlight Relay'], 'number' => 9, 'expected_at' => 1_796_600_000],
                ['series' => ['slug' => 'broken'], 'number' => null, 'expected_at' => 0],
            ]]),
        ]);

        $this->signIn()->artisan('koma:remind')->assertSuccessful();

        $this->assertSame([[
            ['series' => ['slug' => 'starlight-relay', 'title' => 'Starlight Relay'], 'number' => 9, 'expected_at' => 1_796_600_000],
        ]], $this->reminders->episodes);
        $this->assertTrue(collect(app(Schedule::class)->events())
            ->contains(fn ($event) => str_contains($event->command, 'koma:remind') && $event->expression === '0 */6 * * *'));
    }

    public function test_the_background_task_does_nothing_when_signed_out(): void
    {
        $this->artisan('koma:remind')->assertSuccessful();

        $this->assertSame([], $this->reminders->episodes);
    }

    /** @return array<string, mixed> */
    private function card(): array
    {
        return [
            'slug' => 'kaguya-shinomiya',
            'name' => 'Kaguya Shinomiya',
            'name_native' => '四宮かぐや',
            'kind' => 'Human',
            'image_url' => null,
        ];
    }

    /** @return array<string, mixed> */
    private function spotlight(): array
    {
        return $this->card() + [
            'series' => ['slug' => 'kaguya-sama', 'title' => 'Kaguya-sama', 'title_native' => null, 'theme_colour' => '#c8372d', 'cover_url' => null],
            'birthday' => '1 January',
            'oshi_count' => 3,
        ];
    }

    /** @return array<string, mixed> */
    private function bonds(bool $isOshi): array
    {
        return [
            'birthday' => ['label' => '1 January', 'month' => 1, 'day' => 1, 'today' => false, 'days_until' => 29],
            'oshi_count' => $isOshi ? 1 : 0,
            'is_oshi' => $isOshi,
            'oshi_since' => $isOshi ? 'December 2026' : null,
            'wishes' => null,
        ];
    }

    /** @return array<string, mixed> */
    private function character(bool $isOshi): array
    {
        return [
            'character' => $this->card() + [
                'summary' => null,
                'biography' => null,
                'biography_url' => null,
                'gender' => 'Female',
                'affiliation' => null,
                'voices' => [],
                'wikidata_url' => null,
                'series_count' => 1,
            ],
            'appearances' => [],
            'costars' => [],
            'bonds' => $this->bonds($isOshi),
        ];
    }
}
