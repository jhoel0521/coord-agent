<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        // Las entradas de la persona que siguen vigentes: salir borra la suya.
        Schema::create('person_sessions', function (Blueprint $t) {
            $t->string('id_hash', 64)->primary();
            $t->timestamp('last_used_at');
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('person_sessions');
    }
};
