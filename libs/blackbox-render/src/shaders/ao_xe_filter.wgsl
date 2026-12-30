// XeGTAO symmetric edge-aware spatial denoising, adapted to WGSL / FP16 intermediates.
// Copyright (C) 2016-2021, Intel Corporation
// SPDX-License-Identifier: MIT
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.
// Source: GameTechDev/XeGTAO, a5b1686c7ea37788eeb3576b5be47f7c03db532c,
// Source/Rendering/Shaders/XeGTAO.hlsli: UnpackEdges, Denoise (spatial passes).
@group(0) @binding(2) var source_ao: texture_2d<f32>;
@group(0) @binding(3) var filtered_ao: texture_storage_2d<rgba16float,write>;
override FINAL_PASS: bool = true;

fn xe_load(pixel: vec2<i32>) -> vec4<f32> {
    return textureLoad(source_ao,clamp(pixel,vec2<i32>(0),vec2<i32>(params.sizes.zw)-1),0);
}
fn unpack_edges(data: vec4<f32>) -> vec4<f32> {
    let packed=u32(data.z+0.5);
    return vec4<f32>(f32((packed>>6u)&3u),f32((packed>>4u)&3u),f32((packed>>2u)&3u),f32(packed&3u))/3.0;
}

@compute @workgroup_size(8,8)
fn denoise_xe(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= vec2<u32>(params.sizes.zw)) { return; }
    let p=vec2<i32>(id.xy);
    let data=xe_load(p);
    if data.y == 0.0 {
        textureStore(filtered_ao,id.xy,vec4<f32>(1.0,0.0,0.0,0.0));
        return;
    }
    let left=xe_load(p+vec2<i32>(-1,0));
    let right=xe_load(p+vec2<i32>(1,0));
    let top=xe_load(p+vec2<i32>(0,-1));
    let bottom=xe_load(p+vec2<i32>(0,1));
    let l=unpack_edges(left);
    let r=unpack_edges(right);
    let t=unpack_edges(top);
    let b=unpack_edges(bottom);
    var edges=unpack_edges(data)*vec4<f32>(l.y,r.x,t.w,b.z);
    let leak=clamp(1.5-dot(edges,vec4<f32>(1.0)),0.0,1.0)*(0.5/1.5);
    edges=clamp(edges+leak,vec4<f32>(0.0),vec4<f32>(1.0));
    let diagonal=0.425*vec4<f32>(edges.x*l.z+edges.z*t.x,edges.z*t.y+edges.y*r.z,
                                edges.w*b.x+edges.x*l.w,edges.y*r.w+edges.w*b.y);
    let beta=select(0.24,1.2,FINAL_PASS);
    var sum=data.x*beta+dot(vec4<f32>(left.x,right.x,top.x,bottom.x),edges);
    let top_left=xe_load(p+vec2<i32>(-1,-1));
    let top_right=xe_load(p+vec2<i32>(1,-1));
    let bottom_left=xe_load(p+vec2<i32>(-1,1));
    let bottom_right=xe_load(p+vec2<i32>(1,1));
    sum+=dot(vec4<f32>(top_left.x,top_right.x,bottom_left.x,bottom_right.x),diagonal);
    let weight=beta+dot(edges,vec4<f32>(1.0))+dot(diagonal,vec4<f32>(1.0));
    var packed_bent=data.w;
    if params.tuning.z>0.5 {
        let current=unpack_ao_normal(data.w);
        var bent=current*beta;
        let neighbors=array(left,right,top,bottom,top_left,top_right,bottom_left,bottom_right);
        for (var i=0u;i<8u;i++) {
            let neighbor=neighbors[i];
            if neighbor.y<=0.0 { continue; }
            let w=select(edges[i%4u],diagonal[i%4u],i>=4u);
            bent+=unpack_ao_normal(neighbor.w)*w;
        }
        packed_bent=pack_ao_normal(safe_normal(bent,current));
    }
    if !FINAL_PASS {
        textureStore(filtered_ao,id.xy,vec4<f32>(sum/weight,data.yz,packed_bent));
        return;
    }
    let pixel=ao_pixel(p);
    // Use the same scene depth as the neighbours in depth_normal. Rounding just the centre
    // to FP16 can tilt a flat surface enough for the upsampler to reject every tap at 4K.
    let center=position_at(pixel);
    let normal=normal_at(pixel,center);
    if params.tuning.z>0.5 {
        textureStore(filtered_ao,id.xy,vec4<f32>(sum/weight,data.y,pack_ao_normal(normal),packed_bent));
        return;
    }
    textureStore(filtered_ao,id.xy,vec4<f32>(sum/weight,data.y,encode_normal(normal)));
}
