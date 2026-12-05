package net.minecraft.client.renderer.texture;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Packs sprites of arbitrary sizes into the smallest power-of-two atlas they fit in.
 *
 * <p>Sprites are inserted largest first into a guillotine tree: each placed sprite splits the free rectangle it was
 * put in into the space to its right and the space below it. If they do not all fit, the atlas grows along its
 * shorter side and packing starts over, until it fits or the GPU's maximum texture size is exceeded.
 *
 * <p>Each sprite takes a slot with room round it (padding, which the atlas fills with its edge texels repeated
 * outward), so that a lookup a hair outside a sprite reads its own edge. With mipmaps the padding is wider, and each
 * slot is a whole number of times {@code align} in size, the texels of its smallest copy, so that every copy of a
 * sprite starts on a whole texel of its level and nothing of one sprite runs into another's, as Minecraft 26.1's
 * Stitcher lays them out.
 */
final class Stitcher {
    private final int maxSize;
    private final int padding;
    private final int align;
    private final List<AtlasSprite> sprites = new ArrayList<>();
    private int width;
    private int height;

    Stitcher(int maxSize) {
        this(maxSize, 0, 1);
    }

    Stitcher(int maxSize, int padding, int align) {
        this.maxSize = maxSize;
        this.padding = padding;
        this.align = align;
    }

    /** The width of a sprite's slot: it and its padding, made up to a whole number of times the alignment. */
    private int slotWidth(AtlasSprite sprite) {
        return roundUp(sprite.getWidth() + this.padding * 2, this.align);
    }

    private int slotHeight(AtlasSprite sprite) {
        return roundUp(sprite.getHeight() + this.padding * 2, this.align);
    }

    private static int roundUp(int value, int multiple) {
        return (value + multiple - 1) / multiple * multiple;
    }

    void add(AtlasSprite sprite) {
        this.sprites.add(sprite);
    }

    int getWidth() {
        return this.width;
    }

    int getHeight() {
        return this.height;
    }

    /** Lays out every added sprite and records its position and UVs on the sprite. */
    void stitch() {
        Collections.sort(this.sprites, (a, b) -> {
            if (this.slotHeight(a) != this.slotHeight(b)) {
                return this.slotHeight(b) - this.slotHeight(a);
            }

            if (this.slotWidth(a) != this.slotWidth(b)) {
                return this.slotWidth(b) - this.slotWidth(a);
            }

            return a.getName().compareTo(b.getName());
        });
        long area = 0L;
        int widest = 1;
        int tallest = 1;

        for (AtlasSprite sprite : this.sprites) {
            area += (long)this.slotWidth(sprite) * this.slotHeight(sprite);
            widest = Math.max(widest, this.slotWidth(sprite));
            tallest = Math.max(tallest, this.slotHeight(sprite));
        }

        if (widest > this.maxSize || tallest > this.maxSize) {
            throw new StitcherException(
                "A " + widest + "x" + tallest + " texture does not fit in the maximum texture size of " + this.maxSize
            );
        }

        this.width = nextPowerOfTwo(widest);
        this.height = nextPowerOfTwo(tallest);

        while ((long)this.width * this.height < area) {
            this.grow();
        }

        while (!this.tryPack()) {
            this.grow();
        }
    }

    private void grow() {
        if (this.width <= this.height) {
            this.width *= 2;
        } else {
            this.height *= 2;
        }

        if (this.width > this.maxSize || this.height > this.maxSize) {
            throw new StitcherException(
                "Unable to fit " + this.sprites.size() + " textures into a " + this.maxSize + "x" + this.maxSize + " atlas"
            );
        }
    }

    private boolean tryPack() {
        Slot root = new Slot(0, 0, this.width, this.height);
        int[] positions = new int[this.sprites.size() * 2];

        for (int i = 0; i < this.sprites.size(); i++) {
            AtlasSprite sprite = this.sprites.get(i);
            Slot slot = root.insert(this.slotWidth(sprite), this.slotHeight(sprite));
            if (slot == null) {
                return false;
            }

            positions[i * 2] = slot.x;
            positions[i * 2 + 1] = slot.y;
        }

        for (int i = 0; i < this.sprites.size(); i++) {
            this.sprites.get(i).place(positions[i * 2] + this.padding, positions[i * 2 + 1] + this.padding, this.width, this.height, this.padding);
        }

        return true;
    }

    private static int nextPowerOfTwo(int value) {
        int result = 1;

        while (result < value) {
            result <<= 1;
        }

        return result;
    }

    private static final class Slot {
        final int x;
        final int y;
        final int width;
        final int height;
        Slot right;
        Slot below;
        boolean used;

        Slot(int x, int y, int width, int height) {
            this.x = x;
            this.y = y;
            this.width = width;
            this.height = height;
        }

        Slot insert(int w, int h) {
            if (this.used) {
                Slot slot = this.right.insert(w, h);
                return slot != null ? slot : this.below.insert(w, h);
            } else if (w <= this.width && h <= this.height) {
                this.used = true;
                this.right = new Slot(this.x + w, this.y, this.width - w, h);
                this.below = new Slot(this.x, this.y + h, this.width, this.height - h);
                return this;
            } else {
                return null;
            }
        }
    }

    static final class StitcherException extends RuntimeException {
        StitcherException(String message) {
            super(message);
        }
    }
}
