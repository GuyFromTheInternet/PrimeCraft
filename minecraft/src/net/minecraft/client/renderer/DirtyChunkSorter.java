package net.minecraft.client.renderer;

import java.util.Comparator;
import net.minecraft.world.entity.Mob;

public class DirtyChunkSorter implements Comparator<Chunk> {
    private Mob cameraEntity;

    public DirtyChunkSorter(Mob cameraEntity) {
        this.cameraEntity = cameraEntity;
    }

    public int compare(Chunk c0, Chunk c1) {
        boolean i0 = c0.visible;
        boolean i1 = c1.visible;
        if (i0 && !i1) {
            return 1;
        } else if (i1 && !i0) {
            return -1;
        } else {
            double d0 = c0.distanceToSqr(this.cameraEntity);
            double d1 = c1.distanceToSqr(this.cameraEntity);
            if (d0 < d1) {
                return 1;
            } else if (d0 > d1) {
                return -1;
            } else {
                return c0.id < c1.id ? 1 : -1;
            }
        }
    }
}
