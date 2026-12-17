<?php

declare(strict_types=1);

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

// Schema::create(), Schema::table() and after() callbacks that are arrow functions, beside regular closures.
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('arrow_things', fn (Blueprint $table) => $table->string('title'));
        Schema::table('arrow_things', function (Blueprint $table): void {
            $table->after('title', fn (Blueprint $after) => $after->integer('after_arrow'));
            $table->after('title', function (Blueprint $after): void {
                $after->boolean('after_closure');
            });
        });
        Schema::create('closure_things', function (Blueprint $table): void {
            $table->string('body');
        });
        Schema::table('closure_things', fn (Blueprint $table) => $table->integer('author'));
        Schema::table('closure_things', fn (\stdClass $table) => $table->string('not_blueprint'));
    }
};
