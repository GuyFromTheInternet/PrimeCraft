package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class MapSavedData extends SavedData {
    public int xCenter;
    public int zCenter;
    public byte dimension;
    public byte scale;
    public byte[] colors = new byte[16384];
    public int tickCount;
    public List<MapSavedData.MapViewer> viewers = new ArrayList<>();
    private Map<Player, MapSavedData.MapViewer> viewerMap = new HashMap<>();
    public List<MapSavedData.MapMarker> markers = new ArrayList<>();

    public MapSavedData(String id) {
        super(id);
    }

    public void load(CompoundTag tag) {
        this.dimension = tag.getByte("dimension");
        this.xCenter = tag.getInt("xCenter");
        this.zCenter = tag.getInt("zCenter");
        this.scale = tag.getByte("scale");
        if (this.scale < 0) {
            this.scale = 0;
        }

        if (this.scale > 4) {
            this.scale = 4;
        }

        short w = tag.getShort("width");
        short h = tag.getShort("height");
        if (w == 128 && h == 128) {
            this.colors = tag.getByteArray("colors");
        } else {
            byte[] colors = tag.getByteArray("colors");
            this.colors = new byte[16384];
            int xo = (128 - w) / 2;
            int yo = (128 - h) / 2;

            for (int i = 0; i < h; i++) {
                int yt = i + yo;
                if (yt >= 0 || yt < 128) {
                    for (int j = 0; j < w; j++) {
                        int xt = j + xo;
                        if (xt >= 0 || xt < 128) {
                            this.colors[xt + yt * 128] = colors[j + i * w];
                        }
                    }
                }
            }
        }
    }

    public void save(CompoundTag tag) {
        tag.putByte("dimension", this.dimension);
        tag.putInt("xCenter", this.xCenter);
        tag.putInt("zCenter", this.zCenter);
        tag.putByte("scale", this.scale);
        tag.putShort("width", (short)128);
        tag.putShort("height", (short)128);
        tag.putByteArray("colors", this.colors);
    }

    public void updateViewers(Player player, ItemInstance item) {
        if (!this.viewerMap.containsKey(player)) {
            MapSavedData.MapViewer viewer = new MapSavedData.MapViewer(player);
            this.viewerMap.put(player, viewer);
            this.viewers.add(viewer);
        }

        this.markers.clear();

        for (int i = 0; i < this.viewers.size(); i++) {
            MapSavedData.MapViewer viewer = this.viewers.get(i);
            if (!viewer.player.removed && viewer.player.inventory.contains(item)) {
                float xd = (float)(viewer.player.x - this.xCenter) / (1 << this.scale);
                float zd = (float)(viewer.player.z - this.zCenter) / (1 << this.scale);
                byte rw = 64;
                byte rh = 64;
                if (xd >= -rw && zd >= -rh && xd <= rw && zd <= rh) {
                    byte type = 0;
                    byte x = (byte)(xd * 2.0F + 0.5);
                    byte z = (byte)(zd * 2.0F + 0.5);
                    byte rot = (byte)(player.yRot * 16.0F / 360.0F + 0.5);
                    if (this.dimension < 0) {
                        int tt = this.tickCount / 10;
                        rot = (byte)(tt * tt * 34187121 + tt * 121 >> 15 & 15);
                    }

                    if (viewer.player.dimension == this.dimension) {
                        this.markers.add(new MapSavedData.MapMarker(type, x, z, rot));
                    }
                }
            } else {
                this.viewerMap.remove(viewer.player);
                this.viewers.remove(viewer);
            }
        }
    }

    public void setColumnDirty(int x, int y0, int y1) {
        super.setDirty();

        for (int i = 0; i < this.viewers.size(); i++) {
            MapSavedData.MapViewer viewer = this.viewers.get(i);
            if (viewer.yMin[x] < 0 || viewer.yMin[x] > y0) {
                viewer.yMin[x] = y0;
            }

            if (viewer.yMax[x] < 0 || viewer.yMax[x] < y1) {
                viewer.yMax[x] = y1;
            }
        }
    }

    public void handleData(byte[] data) {
        if (data[0] == 0) {
            int x = data[1] & 255;
            int y = data[2] & 255;

            for (int i = 0; i < data.length - 3; i++) {
                this.colors[(i + y) * 128 + x] = data[i + 3];
            }

            this.setDirty();
        } else if (data[0] == 1) {
            this.markers.clear();

            for (int i = 0; i < (data.length - 1) / 3; i++) {
                byte type = (byte)(data[i * 3 + 1] % 16);
                byte x = data[i * 3 + 2];
                byte z = data[i * 3 + 3];
                byte rot = (byte)(data[i * 3 + 1] / 16);
                this.markers.add(new MapSavedData.MapMarker(type, x, z, rot));
            }
        }
    }

    public class MapMarker {
        public byte type;
        public byte x;
        public byte z;
        public byte rotation;

        public MapMarker(byte type, byte x, byte z, byte rotation) {
            this.type = type;
            this.x = x;
            this.z = z;
            this.rotation = rotation;
        }
    }

    public class MapViewer {
        public final Player player;
        public int[] yMin = new int[128];
        public int[] yMax = new int[128];
        private int column = 0;
        private int markerDelay = 0;

        public MapViewer(Player player) {
            this.player = player;

            for (int tt = 0; tt < this.yMin.length; tt++) {
                this.yMin[tt] = 0;
                this.yMax[tt] = 127;
            }
        }
    }
}
