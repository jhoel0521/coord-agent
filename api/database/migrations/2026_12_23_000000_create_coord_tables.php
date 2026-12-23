<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('settings', function (Blueprint $t) {
            $t->string('key')->primary();
            $t->text('value');
        });

        Schema::create('push_subscriptions', function (Blueprint $t) {
            $t->id();
            $t->string('endpoint', 700)->unique();
            $t->string('p256dh');
            $t->string('auth');
            $t->timestamps();
        });

        Schema::create('hosts', function (Blueprint $t) {
            $t->id();
            $t->string('machine_id')->unique();
            $t->string('name');
            $t->string('os')->nullable();
            $t->unsignedInteger('ram_total_mb')->nullable();
            $t->unsignedInteger('ram_free_mb')->nullable();
            $t->unsignedInteger('cpu_threads')->nullable();
            $t->float('cpu_pct')->nullable();
            $t->float('temp_c')->nullable();
            $t->unsignedInteger('margin_mb')->default(3072);
            $t->unsignedInteger('max_temp')->default(85);
            $t->timestamp('seen_at')->nullable();
            $t->timestamps();
        });

        Schema::create('credentials', function (Blueprint $t) {
            $t->id();
            $t->foreignId('host_id')->constrained()->cascadeOnDelete();
            $t->string('tool');
            $t->string('profile')->nullable();
            $t->string('token_hash', 64)->unique();
            $t->timestamp('last_used_at')->nullable();
            $t->timestamps();
            $t->unique(['host_id', 'tool']);
        });

        Schema::create('login_requests', function (Blueprint $t) {
            $t->id();
            $t->string('device_code_hash', 64)->unique();
            $t->string('user_code')->unique();
            $t->string('machine_id');
            $t->string('host_name');
            $t->string('os');
            $t->string('tool');
            $t->string('profile')->nullable();
            $t->string('status')->default('pending'); // pending, approved, rejected, delivered
            $t->timestamp('expires_at');
            $t->timestamps();
        });

        Schema::create('stations', function (Blueprint $t) {
            $t->id();
            $t->foreignId('host_id')->constrained()->cascadeOnDelete();
            $t->string('root', 2000);
            $t->string('section');
            $t->string('project');
            $t->string('goal', 120);
            $t->string('tool');
            $t->string('provider')->nullable();
            $t->string('model')->nullable();
            $t->string('profile')->nullable();
            $t->string('branch')->nullable();
            $t->string('session');
            $t->string('status')->default('working');
            $t->text('note')->nullable();
            $t->unsignedInteger('done')->default(0);
            $t->unsignedInteger('total')->default(0);
            $t->timestamp('reported_at')->nullable();
            $t->timestamp('seen_at')->nullable();
            $t->timestamps();
            $t->unique(['host_id', 'root', 'section']);
        });

        Schema::create('cards', function (Blueprint $t) {
            $t->id();
            $t->foreignId('station_id')->constrained()->cascadeOnDelete();
            $t->string('key');
            $t->string('col'); // doing, todo, done
            $t->boolean('important')->default(false);
            $t->string('title', 120);
            $t->text('summary')->nullable();
            $t->text('section')->nullable();
            $t->text('eta')->nullable();
            $t->text('ref')->nullable();
            $t->unsignedInteger('position')->default(0);
            // El último reporte ya no la trae: sigue solo si es importante y no se leyó.
            $t->boolean('dropped')->default(false);
            $t->timestamp('read_at')->nullable();
            $t->timestamps();
            $t->unique(['station_id', 'key']);
        });

        Schema::create('decisions', function (Blueprint $t) {
            $t->id();
            $t->foreignId('station_id')->constrained()->cascadeOnDelete();
            $t->string('key');
            $t->text('question');
            $t->text('context')->nullable();
            $t->text('example')->nullable();
            $t->json('options');
            $t->boolean('urgent')->default(false);
            $t->text('answer')->nullable();
            $t->timestamp('answered_at', 6)->nullable();
            $t->text('result')->nullable();
            $t->timestamp('applied_at')->nullable();
            $t->timestamps();
            $t->unique(['station_id', 'key']);
        });

        Schema::create('leases', function (Blueprint $t) {
            $t->id();
            $t->foreignId('host_id')->constrained()->cascadeOnDelete();
            $t->foreignId('station_id')->constrained()->cascadeOnDelete();
            $t->string('sub')->nullable();
            $t->string('label', 120);
            $t->unsignedInteger('ram_mb');
            $t->unsignedInteger('cpu')->default(1);
            $t->boolean('heavy')->default(false);
            // queued, running, finished, killed, cancelled, expired, lost
            $t->string('status')->default('queued');
            $t->string('reason')->nullable();
            $t->unsignedInteger('position')->nullable();
            $t->unsignedInteger('used_mb')->nullable();
            $t->unsignedInteger('peak_mb')->nullable();
            $t->integer('exit_code')->nullable();
            $t->unsignedInteger('low_reads')->default(0); // latidos seguidos con la PC casi sin RAM
            $t->unsignedInteger('ttl_seconds');
            $t->timestamp('expires_at');
            $t->timestamp('queued_at')->nullable();
            $t->timestamp('started_at')->nullable();
            $t->timestamp('kill_at')->nullable();
            $t->timestamp('ended_at')->nullable();
            $t->timestamps();
            $t->index(['host_id', 'status']);
        });
    }

    public function down(): void
    {
        foreach (['leases', 'decisions', 'cards', 'stations', 'login_requests', 'credentials', 'hosts', 'push_subscriptions', 'settings'] as $table) {
            Schema::dropIfExists($table);
        }
    }
};
