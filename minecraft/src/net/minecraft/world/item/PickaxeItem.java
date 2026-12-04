package net.minecraft.world.item;

import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

public class PickaxeItem extends DiggerItem {
    private static Tile[] diggables = new Tile[]{
        Tile.stoneBrick,
        Tile.stoneSlab,
        Tile.stoneSlabHalf,
        Tile.rock,
        Tile.sandStone,
        Tile.mossStone,
        Tile.ironOre,
        Tile.ironBlock,
        Tile.coalOre,
        Tile.goldBlock,
        Tile.goldOre,
        Tile.emeraldOre,
        Tile.emeraldBlock,
        Tile.ice,
        Tile.hellRock,
        Tile.lapisOre,
        Tile.lapisBlock
    };

    protected PickaxeItem(int id, Item.Tier tier) {
        super(id, 2, tier, diggables);
    }

    public boolean canDestroySpecial(Tile tile) {
        if (tile == Tile.obsidian) {
            return this.tier.getLevel() == 3;
        } else if (tile == Tile.emeraldBlock || tile == Tile.emeraldOre) {
            return this.tier.getLevel() >= 2;
        } else if (tile == Tile.goldBlock || tile == Tile.goldOre) {
            return this.tier.getLevel() >= 2;
        } else if (tile == Tile.ironBlock || tile == Tile.ironOre) {
            return this.tier.getLevel() >= 1;
        } else if (tile == Tile.lapisBlock || tile == Tile.lapisOre) {
            return this.tier.getLevel() >= 1;
        } else if (tile == Tile.redStoneOre || tile == Tile.redStoneOre_lit) {
            return this.tier.getLevel() >= 2;
        } else {
            return tile.material == Material.stone ? true : tile.material == Material.metal;
        }
    }
}
