<?php

use App\Http\Controllers\Agent\DecisionController;
use App\Http\Controllers\Agent\LeaseController;
use App\Http\Controllers\Agent\LoginController;
use App\Http\Controllers\Agent\StationController;
use Illuminate\Support\Facades\Route;

Route::prefix('v1')->group(function () {
    Route::post('login', [LoginController::class, 'store'])->middleware('throttle:agent-login');
    Route::post('login/token', [LoginController::class, 'token'])->middleware('throttle:agent-token');

    Route::middleware('agent')->group(function () {
        Route::post('start', [StationController::class, 'start']);
        Route::post('report', [StationController::class, 'report']);
        Route::get('status', [StationController::class, 'status']);

        Route::post('decisions', [DecisionController::class, 'store']);
        Route::post('answers', [DecisionController::class, 'answers']);
        Route::post('decisions/{id}/applied', [DecisionController::class, 'applied'])->whereNumber('id');

        Route::post('leases', [LeaseController::class, 'store']);
        Route::post('leases/{id}/beat', [LeaseController::class, 'beat'])->whereNumber('id');
        Route::post('leases/{id}/end', [LeaseController::class, 'end'])->whereNumber('id');
    });
});
