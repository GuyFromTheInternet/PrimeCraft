package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.item.ItemInstance;

public class ContainerSetSlotPacket extends Packet {
    public int containerId;
    public int slot;
    public ItemInstance item;

    public void handle(PacketListener listener) {
        listener.handleContainerSetSlot(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        this.slot = dis.readShort();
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
        dos.writeByte(this.containerId);
        dos.writeShort(this.slot);
        if (this.item == null) {
            dos.writeShort(-1);
        } else {
            dos.writeShort(this.item.id);
            dos.writeByte(this.item.count);
            dos.writeShort(this.item.getAuxValue());
        }
    }

    public int getEstimatedSize() {
        return 8;
    }
}
