<?php

namespace PunFactoryTraitStates;

use Illuminate\Database\Eloquent\Factories\Factory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/** @phpstan-require-extends Widget1Factory */
trait Widget1States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget1> */
class Widget1Factory extends Factory
{
    use Widget1States;

    protected $model = Widget1::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget1 extends Model
{
    /** @use HasFactory<Widget1Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget2Factory */
trait Widget2States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget2> */
class Widget2Factory extends Factory
{
    use Widget2States;

    protected $model = Widget2::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget2 extends Model
{
    /** @use HasFactory<Widget2Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget3Factory */
trait Widget3States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget3> */
class Widget3Factory extends Factory
{
    use Widget3States;

    protected $model = Widget3::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget3 extends Model
{
    /** @use HasFactory<Widget3Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget4Factory */
trait Widget4States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget4> */
class Widget4Factory extends Factory
{
    use Widget4States;

    protected $model = Widget4::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget4 extends Model
{
    /** @use HasFactory<Widget4Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget5Factory */
trait Widget5States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget5> */
class Widget5Factory extends Factory
{
    use Widget5States;

    protected $model = Widget5::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget5 extends Model
{
    /** @use HasFactory<Widget5Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget6Factory */
trait Widget6States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget6> */
class Widget6Factory extends Factory
{
    use Widget6States;

    protected $model = Widget6::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget6 extends Model
{
    /** @use HasFactory<Widget6Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget7Factory */
trait Widget7States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget7> */
class Widget7Factory extends Factory
{
    use Widget7States;

    protected $model = Widget7::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget7 extends Model
{
    /** @use HasFactory<Widget7Factory> */
    use HasFactory;
}

/** @phpstan-require-extends Widget8Factory */
trait Widget8States
{
    public function shiny(): static
    {
        return $this->state(['shiny' => true]);
    }
}

/** @extends Factory<Widget8> */
class Widget8Factory extends Factory
{
    use Widget8States;

    protected $model = Widget8::class;

    /** @return array<string, mixed> */
    public function definition(): array
    {
        return [];
    }
}

class Widget8 extends Model
{
    /** @use HasFactory<Widget8Factory> */
    use HasFactory;
}

function probe(): void
{
    assertType('PunFactoryTraitStates\Widget1', Widget1::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget1>', Widget1::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget2', Widget2::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget2>', Widget2::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget3', Widget3::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget3>', Widget3::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget4', Widget4::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget4>', Widget4::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget5', Widget5::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget5>', Widget5::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget6', Widget6::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget6>', Widget6::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget7', Widget7::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget7>', Widget7::factory()->count(2)->shiny()->create());
    assertType('PunFactoryTraitStates\Widget8', Widget8::factory()->shiny()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunFactoryTraitStates\Widget8>', Widget8::factory()->count(2)->shiny()->create());
}
