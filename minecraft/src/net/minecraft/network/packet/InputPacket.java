package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class InputPacket extends Packet {
    private float xa;
    private float ya;
    private boolean jumping;
    private boolean sneaking;
    private float xRot;
    private float yRot;

    public void read(DataInputStream dis) throws IOException {
        this.xa = dis.readFloat();
        this.ya = dis.readFloat();
        this.xRot = dis.readFloat();
        this.yRot = dis.readFloat();
        this.jumping = dis.readBoolean();
        this.sneaking = dis.readBoolean();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeFloat(this.xa);
        dos.writeFloat(this.ya);
        dos.writeFloat(this.xRot);
        dos.writeFloat(this.yRot);
        dos.writeBoolean(this.jumping);
        dos.writeBoolean(this.sneaking);
    }

    public void handle(PacketListener listener) {
        listener.handleInput(this);
    }

    public int getEstimatedSize() {
        return 18;
    }
}
