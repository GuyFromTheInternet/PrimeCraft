package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class TileEntity {
    private static Map<String, Class<? extends TileEntity>> idClassMap = new HashMap<>();
    private static Map<Class<? extends TileEntity>, String> classIdMap = new HashMap<>();
    public Level level;
    public int x;
    public int y;
    public int z;
    protected boolean removed;

    private static void setId(Class<? extends TileEntity> clazz, String id) {
        if (classIdMap.containsKey(id)) {
            throw new IllegalArgumentException("Duplicate id: " + id);
        }

        idClassMap.put(id, clazz);
        classIdMap.put(clazz, id);
    }

    public void load(CompoundTag tag) {
        this.x = tag.getInt("x");
        this.y = tag.getInt("y");
        this.z = tag.getInt("z");
    }

    public void save(CompoundTag tag) {
        String it = classIdMap.get(this.getClass());
        if (it == null) {
            throw new RuntimeException(this.getClass() + " is missing a mapping! This is a bug!");
        }

        tag.putString("id", it);
        tag.putInt("x", this.x);
        tag.putInt("y", this.y);
        tag.putInt("z", this.z);
    }

    public void tick() {
    }

    public static TileEntity loadStatic(CompoundTag tag) {
        TileEntity entity = null;

        try {
            Class cit = idClassMap.get(tag.getString("id"));
            if (cit != null) {
                entity = (TileEntity)cit.newInstance();
            }
        } catch (Exception e) {
            e.printStackTrace();
        }

        if (entity != null) {
            entity.load(tag);
        } else {
            System.out.println("Skipping TileEntity with id " + tag.getString("id"));
        }

        return entity;
    }

    public int getData() {
        return this.level.getData(this.x, this.y, this.z);
    }

    public void setChanged() {
        if (this.level != null) {
            this.level.tileEntityChanged(this.x, this.y, this.z, this);
        }
    }

    public double distanceToSqr(double xPlayer, double yPlayer, double zPlayer) {
        double xd = this.x + 0.5 - xPlayer;
        double yd = this.y + 0.5 - yPlayer;
        double zd = this.z + 0.5 - zPlayer;
        return xd * xd + yd * yd + zd * zd;
    }

    public Tile getTile() {
        return Tile.tiles[this.level.getTile(this.x, this.y, this.z)];
    }

    public boolean isRemoved() {
        return this.removed;
    }

    public void setRemoved() {
        this.removed = true;
    }

    public void clearRemoved() {
        this.removed = false;
    }

    static {
        setId(FurnaceTileEntity.class, "Furnace");
        setId(ChestTileEntity.class, "Chest");
        setId(RecordPlayerTileEntity.class, "RecordPlayer");
        setId(DispenserTileEntity.class, "Trap");
        setId(SignTileEntity.class, "Sign");
        setId(MobSpawnerTileEntity.class, "MobSpawner");
        setId(MusicTileEntity.class, "Music");
        setId(PistonPieceEntity.class, "Piston");
    }
}
