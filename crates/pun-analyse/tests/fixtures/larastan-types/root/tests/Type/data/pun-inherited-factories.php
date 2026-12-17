<?php

namespace Database\Factories {
    use App\Models\PunFactoryAnimal;
    use App\Models\PunFactoryDog;
    use Illuminate\Database\Eloquent\Factories\Factory;

    /** @extends Factory<PunFactoryAnimal> */
    class PunFactoryAnimalFactory extends Factory
    {
        public function definition(): array
        {
            return [];
        }
    }

    /** @extends Factory<PunFactoryDog> */
    class PunFactoryDogFactory extends Factory
    {
        public function definition(): array
        {
            return [];
        }

        public function trained(): static
        {
            return $this->state(['trained' => true]);
        }
    }
}

namespace App\Models {
    use Database\Factories\PunFactoryAnimalFactory;
    use Database\Factories\PunFactoryDogFactory;
    use Illuminate\Database\Eloquent\Factories\HasFactory;
    use Illuminate\Database\Eloquent\Model;

    class PunFactoryAnimal extends Model
    {
        /** @use HasFactory<PunFactoryAnimalFactory> */
        use HasFactory;
    }

    // inherits HasFactory: the factory of its own conventional name
    class PunFactoryDog extends PunFactoryAnimal
    {
    }

    // inherits HasFactory and has no factory of its name: the parent's bound factory
    class PunFactoryCat extends PunFactoryAnimal
    {
    }

    // binds its own factory
    class PunFactoryPuppy extends PunFactoryAnimal
    {
        /** @use HasFactory<PunFactoryDogFactory> */
        use HasFactory;
    }
}

namespace PunInheritedFactories {
    use App\Models\PunFactoryAnimal;
    use App\Models\PunFactoryCat;
    use App\Models\PunFactoryDog;
    use App\Models\PunFactoryPuppy;

    use function PHPStan\Testing\assertType;

    function dog(): PunFactoryDog
    {
        assertType('Database\Factories\PunFactoryDogFactory', PunFactoryDog::factory());
        assertType('Database\Factories\PunFactoryAnimalFactory', PunFactoryAnimal::factory());
        assertType('Database\Factories\PunFactoryAnimalFactory', PunFactoryCat::factory());
        assertType('App\Models\PunFactoryAnimal', PunFactoryCat::factory()->create());
        assertType('Database\Factories\PunFactoryDogFactory', PunFactoryPuppy::factory());

        return PunFactoryDog::factory()->trained()->create();
    }
}
