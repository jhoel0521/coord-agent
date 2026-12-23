<?php

use App\Http\Controllers\Human\BoardController;
use App\Http\Controllers\Human\CardController;
use App\Http\Controllers\Human\DecisionController;
use App\Http\Controllers\Human\HostController;
use App\Http\Controllers\Human\LeaseController;
use App\Http\Controllers\Human\LoginController;
use App\Http\Controllers\Human\PushController;
use App\Http\Controllers\Human\SessionController;
use App\Http\Controllers\Human\SettingsController;
use Illuminate\Support\Facades\Route;

Route::prefix('api/ui')->group(function () {
    Route::get('session', [SessionController::class, 'show']);
    Route::post('login', [SessionController::class, 'store']);
    Route::post('logout', [SessionController::class, 'destroy']);

    Route::middleware('person')->group(function () {
        Route::get('board', [BoardController::class, 'show']);
        Route::post('cards/read', [CardController::class, 'read']);

        Route::post('decisions/{id}/answer', [DecisionController::class, 'answer'])->whereNumber('id');
        Route::delete('decisions/{id}', [DecisionController::class, 'destroy'])->whereNumber('id');

        Route::get('logins/{user_code}', [LoginController::class, 'show']);
        Route::post('logins/{user_code}', [LoginController::class, 'update']);

        Route::put('settings', [SettingsController::class, 'update']);
        Route::patch('hosts/{id}', [HostController::class, 'update'])->whereNumber('id');
        Route::delete('credentials/{id}', [HostController::class, 'destroyCredential'])->whereNumber('id');
        Route::delete('stations/{id}', [HostController::class, 'destroyStation'])->whereNumber('id');
        Route::delete('leases/{id}', [LeaseController::class, 'destroy'])->whereNumber('id');

        Route::post('push', [PushController::class, 'store']);
        Route::delete('push', [PushController::class, 'destroy']);
        Route::post('push/test', [PushController::class, 'test']);
    });
});
