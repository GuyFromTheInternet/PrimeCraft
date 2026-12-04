package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.item.ItemInstance;

public class UseItemPacket extends Packet {
    public int x;
    public int y;
    public int z;
    public int face;
    public ItemInstance item;

    public UseItemPacket() {
    }

    public UseItemPacket(int x, int y, int z, int face, ItemInstance item) {
        this.x = x;
        this.y = y;
        this.z = z;
        this.face = face;
        this.item = item;
    }

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.read();
        this.z = dis.readInt();
        this.face = dis.read();
        short id = dis.readShort();
        if (id >= 0) {
            byte count = dis.readByte();
            short damage = dis.readShort();
            this.item = new ItemInstance(id, count, damage);
        } else {
            this.item = null;
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.write(this.y);
        dos.writeInt(this.z);
        dos.write(this.face);
        if (this.item == null) {
            dos.writeShort(-1);
        } else {
            dos.writeShort(this.item.id);
            dos.writeByte(this.item.count);
            dos.writeShort(this.item.getAuxValue());
        }
    }

    public void handle(PacketListener listener) {
        listener.handleUseItem(this);
    }

    public int getEstimatedSize() {
        return 15;
    }
}
