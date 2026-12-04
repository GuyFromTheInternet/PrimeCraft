package net.minecraft.world.item;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.tile.Tile;

public class DiggerItem extends Item {
    private Tile[] tiles;
    private float speed = 4.0F;
    private int attackDamage;
    protected Item.Tier tier;

    protected DiggerItem(int id, int attackDamage, Item.Tier tier, Tile[] tiles) {
        super(id);
        this.tier = tier;
        this.tiles = tiles;
        this.maxStackSize = 1;
        this.setMaxDamage(tier.getUses());
        this.speed = tier.getSpeed();
        this.attackDamage = attackDamage + tier.getAttackDamageBonus();
    }

    public float getDestroySpeed(ItemInstance itemInstance, Tile tile) {
        for (int i = 0; i < this.tiles.length; i++) {
            if (this.tiles[i] == tile) {
                return this.speed;
            }
        }

        return 1.0F;
    }

    public boolean hurtEnemy(ItemInstance itemInstance, Mob mob, Mob attacker) {
        itemInstance.hurt(2, attacker);
        return true;
    }

    public boolean mineBlock(ItemInstance itemInstance, int tile, int x, int y, int z, Mob attacker) {
        itemInstance.hurt(1, attacker);
        return true;
    }

    public int getAttackDamage(Entity entity) {
        return this.attackDamage;
    }

    public boolean isHandEquipped() {
        return true;
    }
}
