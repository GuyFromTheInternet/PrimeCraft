package net.minecraft.world.entity;

import net.minecraft.world.level.Level;

public abstract class LevelEntity extends Entity {
    public LevelEntity(Level level) {
        super(level);
    }
}
