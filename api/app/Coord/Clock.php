<?php

namespace App\Coord;

use Carbon\CarbonImmutable;

/** Horario de reportes: :00 y :30, o solo :00 cuando la persona no está disponible. */
final class Clock
{
    public function __construct(
        private string $tz,
        private string $mode = 'auto',
        private string $from = '22:00',
        private string $to = '08:00',
    ) {}

    public static function current(): self
    {
        $s = Settings::all();

        return new self(config('coord.timezone'), $s['mode'], $s['quiet_from'], $s['quiet_to']);
    }

    public function quiet(CarbonImmutable $at): bool
    {
        if ($this->mode !== 'auto') {
            return $this->mode === 'away';
        }
        $time = $at->setTimezone($this->tz)->format('H:i');

        return $this->from <= $this->to
            ? $time >= $this->from && $time < $this->to
            : $time >= $this->from || $time < $this->to;
    }

    public function next(CarbonImmutable $now): CarbonImmutable
    {
        $slot = $this->floor($now)->addMinutes(30);

        return ($slot->minute === 30 && $this->quiet($slot) ? $slot->addMinutes(30) : $slot)->utc();
    }

    public function previous(CarbonImmutable $now): CarbonImmutable
    {
        $slot = $this->floor($now);

        return $slot->minute === 30 && $this->quiet($slot) ? $slot->subMinutes(30) : $slot;
    }

    /** Un agente en marcha está atrasado si pasó un horario (con 6 minutos de gracia) y no reportó para él. */
    public function late(?CarbonImmutable $reportedAt, string $status, CarbonImmutable $now): bool
    {
        if (in_array($status, ['idle', 'done'], true) || $reportedAt === null) {
            return false;
        }

        return $reportedAt < $this->previous($now->subMinutes(6))->subMinutes(2);
    }

    private function floor(CarbonImmutable $at): CarbonImmutable
    {
        $local = $at->setTimezone($this->tz);

        return $local->setTime($local->hour, $local->minute < 30 ? 0 : 30);
    }
}
