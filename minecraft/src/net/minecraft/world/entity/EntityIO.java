package net.minecraft.world.entity;

import com.mojang.nbt.CompoundTag;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import net.minecraft.world.entity.animal.Chicken;
import net.minecraft.world.entity.animal.Cow;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.animal.Squid;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.Giant;
import net.minecraft.world.entity.monster.Monster;
import net.minecraft.world.entity.monster.PigZombie;
import net.minecraft.world.entity.monster.Skeleton;
import net.minecraft.world.entity.monster.Slime;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.entity.projectile.Snowball;
import net.minecraft.world.level.Level;

public class EntityIO {
    private static Map<String, Class<? extends Entity>> idClassMap = new HashMap<>();
    private static Map<Class<? extends Entity>, String> classIdMap = new HashMap<>();
    private static Map<Integer, Class<? extends Entity>> numClassMap = new HashMap<>();
    private static Map<Class<? extends Entity>, Integer> classNumMap = new HashMap<>();

    private static void setId(Class<? extends Entity> clazz, String id, int idNum) {
        idClassMap.put(id, clazz);
        classIdMap.put(clazz, id);
        numClassMap.put(idNum, clazz);
        classNumMap.put(clazz, idNum);
    }

    public static Entity newEntity(String tag, Level level) {
        Entity entity = null;

        try {
            Class cit = idClassMap.get(tag);
            if (cit != null) {
                entity = (Entity)cit.getConstructor(Level.class).newInstance(level);
            }
        } catch (Exception e) {
            e.printStackTrace();
        }

        return entity;
    }

    public static Entity loadStatic(CompoundTag tag, Level level) {
        Entity entity = null;

        try {
            Class cit = idClassMap.get(tag.getString("id"));
            if (cit != null) {
                entity = (Entity)cit.getConstructor(Level.class).newInstance(level);
            }
        } catch (Exception e) {
            e.printStackTrace();
        }

        if (entity != null) {
            entity.load(tag);
        } else {
            System.out.println("Skipping Entity with id " + tag.getString("id"));
        }

        return entity;
    }

    public static Entity newById(int id, Level level) {
        Entity entity = null;

        try {
            Class e = numClassMap.get(id);
            if (e != null) {
                entity = (Entity)e.getConstructor(Level.class).newInstance(level);
            }
        } catch (Exception e) {
            e.printStackTrace();
        }

        if (entity == null) {
            System.out.println("Skipping Entity with id " + id);
        }

        return entity;
    }

    /** The save ids of every registered entity type, such as "Pig" or "PrimedTnt". */
    public static Set<String> getIds() {
        return Collections.unmodifiableSet(idClassMap.keySet());
    }

    public static Class<? extends Entity> getClassById(String id) {
        return idClassMap.get(id);
    }

    public static int getId(Entity e) {
        return classNumMap.get(e.getClass());
    }

    public static String getEncodeId(Entity e) {
        return classIdMap.get(e.getClass());
    }

    static {
        setId(Arrow.class, "Arrow", 10);
        setId(Snowball.class, "Snowball", 11);
        setId(ItemEntity.class, "Item", 1);
        setId(Painting.class, "Painting", 9);
        setId(Mob.class, "Mob", 48);
        setId(Monster.class, "Monster", 49);
        setId(Creeper.class, "Creeper", 50);
        setId(Skeleton.class, "Skeleton", 51);
        setId(Spider.class, "Spider", 52);
        setId(Giant.class, "Giant", 53);
        setId(Zombie.class, "Zombie", 54);
        setId(Slime.class, "Slime", 55);
        setId(Ghast.class, "Ghast", 56);
        setId(PigZombie.class, "PigZombie", 57);
        setId(Pig.class, "Pig", 90);
        setId(Sheep.class, "Sheep", 91);
        setId(Cow.class, "Cow", 92);
        setId(Chicken.class, "Chicken", 93);
        setId(Squid.class, "Squid", 94);
        setId(Wolf.class, "Wolf", 95);
        setId(PrimedTnt.class, "PrimedTnt", 20);
        setId(FallingTile.class, "FallingSand", 21);
        setId(Minecart.class, "Minecart", 40);
        setId(Boat.class, "Boat", 41);
    }
}
