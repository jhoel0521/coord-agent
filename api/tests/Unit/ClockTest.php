<?php

namespace Tests\Unit;

use App\Coord\Clock;
use Carbon\CarbonImmutable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

class ClockTest extends TestCase
{
    private const TZ = 'America/Lima';

    private function at(string $time): CarbonImmutable
    {
        return CarbonImmutable::parse("2026-12-23 {$time}", self::TZ)->utc();
    }

    private function next(string $time, string $mode = 'auto'): string
    {
        $next = (new Clock(self::TZ, $mode))->next($this->at($time));
        $this->assertSame('UTC', $next->timezoneName);

        return $next->setTimezone(self::TZ)->format('H:i');
    }

    #[DataProvider('slots')]
    public function test_next_report(string $now, string $expected): void
    {
        $this->assertSame($expected, $this->next($now));
    }

    public static function slots(): array
    {
        return [
            ['14:05', '14:30'], ['14:29', '14:30'], ['14:30', '15:00'],
            ['21:45', '22:00'], ['21:59', '22:00'], ['22:00', '23:00'], ['22:10', '23:00'],
            ['23:00', '00:00'],
            ['07:20', '08:00'], ['07:59', '08:00'], ['08:00', '08:30'],
        ];
    }

    public function test_travel_mode_is_hourly_and_available_mode_ignores_the_window(): void
    {
        $this->assertSame('11:00', $this->next('10:10', 'away'));
        $this->assertSame('12:00', $this->next('11:00', 'away'));
        $this->assertSame('22:30', $this->next('22:10', 'available'));
    }

    public function test_late_agents(): void
    {
        $clock = new Clock(self::TZ);
        $late = fn (string $reported, string $now, string $status = 'working') => $clock->late($this->at($reported), $status, $this->at($now));

        $this->assertTrue($late('14:01', '14:36'));
        $this->assertFalse($late('14:01', '14:35'));
        // Hasta 2 minutos antes cuenta como el reporte de ese horario; antes de eso no.
        $this->assertFalse($late('14:28', '14:36'));
        $this->assertTrue($late('14:27', '14:36'));
        $this->assertTrue($late('14:01', '14:36', 'blocked'));
        $this->assertFalse($late('14:01', '14:36', 'done'));
        $this->assertFalse($late('14:01', '14:36', 'idle'));
        $this->assertFalse($clock->late(null, 'working', $this->at('14:36')));
    }
}
